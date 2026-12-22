//! Discord RPC over IPC: framing, handshake and request/response matching.

use std::{collections::VecDeque, fmt, io, time::Duration};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};

use crate::i18n::tr;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

const RPC_VERSION: u32 = 1;
const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub enum RpcError {
    Closed {
        code: Option<i64>,
        message: String,
    },
    Timeout(String),
    Api {
        command: String,
        code: i64,
        message: String,
    },
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for RpcError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&match self {
            Self::Closed { message, .. } => tr!(
                "Discord cerró la conexión: {message}",
                "Discord closed the connection: {message}",
                "O Discord fechou a conexão: {message}"
            ),
            Self::Timeout(command) => tr!(
                "Discord no respondió a {command}",
                "Discord did not answer {command}",
                "O Discord não respondeu a {command}"
            ),
            Self::Api {
                command,
                code,
                message,
            } => tr!(
                "Discord rechazó {command}: {message} (código {code})",
                "Discord rejected {command}: {message} (code {code})",
                "O Discord recusou {command}: {message} (código {code})"
            ),
            Self::Io(error) => tr!(
                "Error de comunicación con Discord: {error}",
                "Error talking to Discord: {error}",
                "Erro de comunicação com o Discord: {error}"
            ),
            Self::Json(error) => tr!(
                "Respuesta inesperada de Discord: {error}",
                "Unexpected answer from Discord: {error}",
                "Resposta inesperada do Discord: {error}"
            ),
        })
    }
}

impl std::error::Error for RpcError {}

impl From<io::Error> for RpcError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for RpcError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

struct Frame {
    opcode: u32,
    payload: Vec<u8>,
}

#[derive(Debug, Deserialize)]
struct Message {
    nonce: Option<String>,
    evt: Option<String>,
    #[serde(default)]
    data: Value,
}

#[derive(Debug)]
pub struct RpcEvent {
    pub name: String,
    pub data: Value,
}

pub struct RpcClient {
    writer: Box<dyn AsyncWrite + Send + Unpin>,
    frames: mpsc::Receiver<io::Result<Frame>>,
    reader_task: JoinHandle<()>,
    /// Events received while waiting for a command response.
    pending: VecDeque<RpcEvent>,
    next_nonce: u64,
}

impl Drop for RpcClient {
    fn drop(&mut self) {
        self.reader_task.abort();
    }
}

impl RpcClient {
    /// Performs the handshake and waits for the READY event.
    pub async fn connect<S>(stream: S, client_id: &str) -> Result<Self, RpcError>
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let (mut reader, writer) = tokio::io::split(stream);
        let (sender, frames) = mpsc::channel(64);
        // Partial reads are not cancel-safe, so a dedicated task owns the read half.
        let reader_task = tokio::spawn(async move {
            loop {
                let frame = read_frame(&mut reader).await;
                let failed = frame.is_err();
                if sender.send(frame).await.is_err() || failed {
                    break;
                }
            }
        });
        let mut client = Self {
            writer: Box::new(writer),
            frames,
            reader_task,
            pending: VecDeque::new(),
            next_nonce: 1,
        };

        let handshake = json!({ "v": RPC_VERSION, "client_id": client_id });
        write_frame(
            &mut client.writer,
            OP_HANDSHAKE,
            &serde_json::to_vec(&handshake)?,
        )
        .await?;
        timeout(REQUEST_TIMEOUT, client.wait_until_ready())
            .await
            .map_err(|_| RpcError::Timeout("handshake".into()))??;
        Ok(client)
    }

    async fn wait_until_ready(&mut self) -> Result<(), RpcError> {
        loop {
            let message = self.receive().await?;
            match message.evt.as_deref() {
                Some("READY") => return Ok(()),
                Some("ERROR") => return Err(api_error("handshake", &message.data)),
                _ => {}
            }
        }
    }

    pub async fn request(&mut self, command: &str, args: Value) -> Result<Value, RpcError> {
        self.send_command(command, None, args, REQUEST_TIMEOUT)
            .await
    }

    pub async fn request_with_timeout(
        &mut self,
        command: &str,
        args: Value,
        limit: Duration,
    ) -> Result<Value, RpcError> {
        self.send_command(command, None, args, limit).await
    }

    pub async fn subscribe(&mut self, event: &str, args: Value) -> Result<(), RpcError> {
        self.send_command("SUBSCRIBE", Some(event), args, REQUEST_TIMEOUT)
            .await
            .map(drop)
    }

    pub async fn unsubscribe(&mut self, event: &str, args: Value) -> Result<(), RpcError> {
        self.send_command("UNSUBSCRIBE", Some(event), args, REQUEST_TIMEOUT)
            .await
            .map(drop)
    }

    pub async fn next_event(&mut self) -> Result<RpcEvent, RpcError> {
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Ok(event);
            }
            let message = self.receive().await?;
            self.queue_event(message)?;
        }
    }

    /// Keeps only the queued events accepted by the filter.
    pub fn retain_pending(&mut self, keep: impl FnMut(&RpcEvent) -> bool) {
        self.pending.retain(keep);
    }

    async fn send_command(
        &mut self,
        command: &str,
        event: Option<&str>,
        args: Value,
        limit: Duration,
    ) -> Result<Value, RpcError> {
        let label = event.map_or_else(|| command.to_owned(), |event| format!("{command} {event}"));
        let nonce = self.next_nonce.to_string();
        self.next_nonce += 1;

        let mut payload = json!({ "cmd": command, "nonce": nonce, "args": args });
        if let Some(event) = event {
            payload["evt"] = event.into();
        }
        write_frame(&mut self.writer, OP_FRAME, &serde_json::to_vec(&payload)?).await?;

        timeout(limit, self.wait_for_response(&nonce, &label))
            .await
            .map_err(|_| RpcError::Timeout(label.clone()))?
    }

    async fn wait_for_response(&mut self, nonce: &str, label: &str) -> Result<Value, RpcError> {
        loop {
            let message = self.receive().await?;
            if message.nonce.as_deref() == Some(nonce) {
                return if message.evt.as_deref() == Some("ERROR") {
                    Err(api_error(label, &message.data))
                } else {
                    Ok(message.data)
                };
            }
            self.queue_event(message)?;
        }
    }

    fn queue_event(&mut self, message: Message) -> Result<(), RpcError> {
        // A nonce means a late response to a command that already timed out.
        if message.nonce.is_some() {
            return Ok(());
        }
        match message.evt {
            Some(name) if name == "ERROR" => Err(api_error("evento", &message.data)),
            Some(name) => {
                self.pending.push_back(RpcEvent {
                    name,
                    data: message.data,
                });
                Ok(())
            }
            None => Ok(()),
        }
    }

    async fn receive(&mut self) -> Result<Message, RpcError> {
        loop {
            let frame = match self.frames.recv().await {
                Some(Ok(frame)) => frame,
                Some(Err(error)) if is_disconnect(&error) => return Err(closed()),
                Some(Err(error)) => return Err(error.into()),
                None => return Err(closed()),
            };
            match frame.opcode {
                OP_FRAME => return Ok(serde_json::from_slice(&frame.payload)?),
                OP_PING => write_frame(&mut self.writer, OP_PONG, &frame.payload).await?,
                OP_CLOSE => {
                    let body: Value = serde_json::from_slice(&frame.payload).unwrap_or_default();
                    return Err(RpcError::Closed {
                        code: body["code"].as_i64(),
                        message: body["message"].as_str().map_or_else(no_detail, Into::into),
                    });
                }
                _ => {}
            }
        }
    }
}

pub fn no_detail() -> String {
    tr!("sin detalle", "no details", "sem detalhes")
}

fn closed() -> RpcError {
    RpcError::Closed {
        code: None,
        message: tr!(
            "la conexión terminó",
            "the connection ended",
            "a conexão terminou"
        ),
    }
}

fn is_disconnect(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
    )
}

fn api_error(command: &str, data: &Value) -> RpcError {
    RpcError::Api {
        command: command.into(),
        code: data["code"].as_i64().unwrap_or_default(),
        message: data["message"].as_str().map_or_else(no_detail, Into::into),
    }
}

async fn read_frame<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Frame> {
    let opcode = reader.read_u32_le().await?;
    let length = reader.read_u32_le().await? as usize;
    if length > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            tr!(
                "frame demasiado grande",
                "frame too large",
                "frame grande demais"
            ),
        ));
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload).await?;
    Ok(Frame { opcode, payload })
}

async fn write_frame<W: AsyncWrite + Unpin + ?Sized>(
    writer: &mut W,
    opcode: u32,
    payload: &[u8],
) -> io::Result<()> {
    // A single write keeps header and body together on the pipe.
    let mut bytes = Vec::with_capacity(8 + payload.len());
    bytes.extend_from_slice(&opcode.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(payload);
    writer.write_all(&bytes).await?;
    writer.flush().await
}

#[cfg(test)]
pub mod testing {
    //! Server side of the protocol, for tests with an in-memory stream.

    use super::*;

    pub async fn read_json<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<(u32, Value)> {
        let frame = read_frame(reader).await?;
        Ok((frame.opcode, serde_json::from_slice(&frame.payload)?))
    }

    pub async fn write_json<W: AsyncWrite + Unpin>(writer: &mut W, opcode: u32, body: &Value) {
        write_frame(writer, opcode, &serde_json::to_vec(body).unwrap())
            .await
            .unwrap();
    }

    pub async fn accept_handshake<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) {
        let (opcode, body) = read_json(stream).await.unwrap();
        assert_eq!(opcode, OP_HANDSHAKE);
        assert_eq!(body["v"], 1);
        write_json(
            stream,
            OP_FRAME,
            &json!({ "cmd": "DISPATCH", "evt": "READY", "data": {}, "nonce": null }),
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::{testing::*, *};

    #[tokio::test]
    async fn frame_matches_the_documented_layout() {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, OP_FRAME, b"{}").await.unwrap();
        assert_eq!(bytes, [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }

    #[tokio::test]
    async fn oversized_frame_is_rejected() {
        let mut header = OP_FRAME.to_le_bytes().to_vec();
        header.extend_from_slice(&u32::MAX.to_le_bytes());
        let error = read_frame(&mut header.as_slice()).await.err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn answers_ping_and_keeps_events_received_before_a_response() {
        let (local, mut remote) = tokio::io::duplex(4096);
        let server = tokio::spawn(async move {
            accept_handshake(&mut remote).await;
            let (_, request) = read_json(&mut remote).await.unwrap();
            write_json(&mut remote, OP_PING, &json!({ "beat": 7 })).await;
            let (opcode, body) = read_json(&mut remote).await.unwrap();
            assert_eq!((opcode, body), (OP_PONG, json!({ "beat": 7 })));
            let event =
                json!({ "cmd": "DISPATCH", "evt": "SPEAKING_START", "data": { "user_id": "1" } });
            write_json(&mut remote, OP_FRAME, &event).await;
            let response = json!({ "cmd": "X", "nonce": request["nonce"], "data": "done" });
            write_json(&mut remote, OP_FRAME, &response).await;
            remote
        });

        let mut client = RpcClient::connect(local, "id").await.unwrap();
        assert_eq!(client.request("X", json!({})).await.unwrap(), "done");
        assert_eq!(client.next_event().await.unwrap().name, "SPEAKING_START");
        drop(server.await.unwrap());
        assert!(matches!(
            client.next_event().await,
            Err(RpcError::Closed { .. })
        ));
    }

    #[tokio::test]
    async fn close_frame_reports_its_code() {
        let (local, mut remote) = tokio::io::duplex(4096);
        tokio::spawn(async move {
            read_json(&mut remote).await.unwrap();
            let body = json!({ "code": 4000, "message": "Invalid Client ID" });
            write_json(&mut remote, OP_CLOSE, &body).await;
        });
        assert!(matches!(
            RpcClient::connect(local, "id").await,
            Err(RpcError::Closed {
                code: Some(4000),
                ..
            })
        ));
    }
}
