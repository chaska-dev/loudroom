// Without this, Windows would open a console next to the panel.
#![windows_subsystem = "windows"]

mod app;
mod autostart;
mod capture;
mod color;
mod config;
mod credentials;
mod designs;
mod i18n;
mod images;
mod instance;
mod models;
mod options;
mod panel;
mod scene;
mod server;
mod update;
mod voice;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    rc::Rc,
    sync::Arc,
};

use tokio::sync::{Notify, mpsc};

use crate::{
    app::{Command, Core},
    config::ConfigStore,
    designs::DesignStore,
    i18n::{Language, tr},
    images::ImageStore,
    panel::{Backend, PanelHost},
    scene::Scene,
    update::{UPDATED_ARGUMENT, Updater},
};

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Options {
    simulate: bool,
    hidden: bool,
    /// Opened by the previous version, which may still be closing.
    updated: bool,
}

fn main() -> ExitCode {
    Language::of_system().make_current();
    match parse_options(std::env::args().skip(1)).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // There is no console in release builds, so a dialog is needed.
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Loudroom")
                .set_description(error.to_string())
                .show();
            ExitCode::FAILURE
        }
    }
}

fn parse_options(args: impl Iterator<Item = String>) -> AppResult<Options> {
    let mut options = Options::default();
    for arg in args {
        match arg.as_str() {
            "--simulate" => options.simulate = true,
            "--hidden" => options.hidden = true,
            UPDATED_ARGUMENT => options.updated = true,
            _ => return Err(unknown_option(&arg).into()),
        }
    }
    Ok(options)
}

fn unknown_option(option: &str) -> String {
    tr!(
        "Opción desconocida: {option}\n\nUso: loudroom [--simulate] [--hidden]\n\n--simulate  Usa personas simuladas, sin Discord\n--hidden    Inicia en la bandeja, sin abrir el panel",
        "Unknown option: {option}\n\nUsage: loudroom [--simulate] [--hidden]\n\n--simulate  Uses simulated people, without Discord\n--hidden    Starts in the tray, without opening the panel",
        "Opção desconhecida: {option}\n\nUso: loudroom [--simulate] [--hidden]\n\n--simulate  Usa pessoas simuladas, sem o Discord\n--hidden    Inicia na bandeja, sem abrir o painel"
    )
}

/// Fake people must not end up in the real config.
fn profile_directory(root: &Path, options: &Options) -> PathBuf {
    if options.simulate {
        root.join("simulated")
    } else {
        root.into()
    }
}

fn run(options: Options) -> AppResult<()> {
    if options.updated {
        update::wait_for_old_version();
    }
    let root = config::data_directory()?;
    let config = ConfigStore::new(&profile_directory(&root, &options)).load()?;
    let port = config.port;
    if let Some(language) = config.language {
        language.make_current();
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let listener = match runtime.block_on(server::bind(port)) {
        Ok(listener) => listener,
        // Windows starts the app hidden, and then nobody asked for the panel.
        Err(_) if instance::find(port, !options.hidden) => return Ok(()),
        Err(error) => {
            return Err(tr!("No se pudo usar el puerto {port}. Lo usa otro programa, o una versión anterior de la app. Revisa la bandeja.\n\n{error}", "Could not use port {port}. Another program is using it, or an older version of the app. Check the tray.\n\n{error}", "Não foi possível usar a porta {port}. Outro programa a usa, ou uma versão anterior do app. Veja a bandeja.\n\n{error}").into());
        }
    };
    let opened_again = Arc::new(Notify::new());
    let bell = opened_again.clone();
    if let Err(error) = instance::listen(port, move || bell.notify_one()) {
        eprintln!("Opening the app again will not show the panel: {error}");
    }

    // The port is free, so no other copy is using the data.
    update::remove_leftovers();
    let directory = profile_directory(&config::rename_old_directory(root), &options);
    if let Err(error) = autostart::replace_old_entry() {
        eprintln!("Could not update the start with Windows: {error}");
    }
    let store = ConfigStore::new(&directory);
    let images = ImageStore::new(&directory);
    let designs = DesignStore::new(&directory);

    let (commands, command_receiver) = mpsc::unbounded_channel();
    let scene = Scene::new(config, images.cached_avatars());
    let core = Core::new(
        store,
        images.clone(),
        designs.clone(),
        scene,
        options.simulate,
        commands.clone(),
    );
    let state = core.panel_updates();
    runtime.spawn(server::serve(
        listener,
        core.scene_updates(),
        core.preview_updates(),
        images.clone(),
        designs.clone(),
    ));
    let core = runtime.spawn(core.run(command_receiver));

    let updater = Updater::new()?;
    runtime.spawn(updater.clone().check_periodically());

    let host = PanelHost::new(Backend {
        runtime: runtime.handle().clone(),
        commands: commands.clone(),
        state,
        images,
        designs,
        updater: updater.clone(),
        port,
    });
    let tray = host.create_tray()?;
    let shown = Rc::downgrade(&host);
    slint::spawn_local(async move {
        loop {
            opened_again.notified().await;
            let Some(host) = shown.upgrade() else { return };
            host.show();
        }
    })?;
    if !options.hidden {
        host.show();
    }
    slint::run_event_loop_until_quit()?;

    host.close();
    drop(tray);
    // The core writes pending changes before it stops.
    let _ = commands.send(Command::Quit);
    runtime.block_on(core)?;
    // An open file dialog must not keep the process alive.
    runtime.shutdown_background();
    let arguments: &[&str] = if options.simulate {
        &["--simulate"]
    } else {
        &[]
    };
    updater.restart(arguments).map_err(|error| {
        tr!("La versión nueva ya está instalada, pero no se pudo abrir. Ábrela tú.\n\n{error}", "The new version is installed, but it could not be opened. Open it yourself.\n\n{error}", "A versão nova já está instalada, mas não foi possível abri-la. Abra você.\n\n{error}")
    })?;
    Ok(())
}
