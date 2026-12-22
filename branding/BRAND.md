# Guía de marca de Loudroom

![Lámina de marca](guia.png)

**Loudroom** muestra en OBS a la gente de tu canal de voz. El nombre es la idea completa: una
sala con ruido.

## Nombre

- Se escribe **Loudroom**: una sola palabra, con L mayúscula. En rutas y comandos, `loudroom`.
- No se escribe "Loud Room", "LoudRoom" ni "LOUDROOM".
- No uses "Discord" en el nombre ni en el logo: es una marca ajena. Para explicar qué hace,
  basta con "para Discord" y aclarar que no está afiliada.

## Logo

La marca es una puerta. El arco de afuera es también la onda de sonido que sale de la sala.

| Archivo en [`logo/`](logo) | Cuándo se usa |
| --- | --- |
| `loudroom-on-dark.svg` | Principal. Sobre fondos oscuros. |
| `loudroom-on-light.svg` | Sobre fondos claros. |
| `loudroom-on-orange.svg` | Sobre el naranja de la marca. |
| `loudroom-white.svg`, `loudroom-black.svg` | Cuando solo se puede usar un color. |
| `mark-*.svg` | La puerta sola, en las mismas versiones. |
| `icon.svg` | Icono de la app, desde 32 px. |
| `icon-small.svg` | Icono de 16 a 24 px, como la bandeja. Tiene menos margen. |

Las letras del logo ya son trazos: no hace falta instalar la fuente.

- **Espacio libre:** deja alrededor al menos el ancho del arco pequeño, un tercio de la marca.
- **Tamaño mínimo:** 96 px de ancho para el logo completo. Más chico, usa solo la marca.
- **No** lo gires, deformes, delinees ni le pongas sombra o degradado. **No** cambies sus
  colores ni escribas el nombre con otra letra al lado de la marca.

## Colores

| Nombre | Hex | Uso |
| --- | --- | --- |
| Naranja Loudroom | `#FF5533` | La marca, el botón principal y lo que está elegido o en uso |
| Naranja claro | `#FF7052` | El botón principal con el ratón encima |
| Tinta | `#2A0B06` | Todo lo que va sobre naranja |
| Crema | `#FFF1EC` | Texto principal sobre oscuro y fondos claros |

### Neutros del panel

El panel tiene tres temas, que se eligen en **Ajustes > Loudroom**. Negro es el inicial.
Claro usa grises neutros y Rojizo es un oscuro cálido, con un toque del naranja.

| Nombre | Negro | Claro | Rojizo | Uso |
| --- | --- | --- | --- | --- |
| Fondo | `#0B0B0C` | `#F4F4F5` | `#141111` | Fondo |
| Riel | `#050506` | `#E9E9EC` | `#0E0B0B` | Fondo de la ventana |
| Superficie | `#151517` | `#FFFFFF` | `#1D1918` | Tarjetas y paneles |
| Relieve | `#262629` | `#DEDEE3` | `#2B2524` | Elemento activo o con el ratón encima |
| Fondo de imagen | `#1F1F22` | `#ECECEF` | `#282221` | Detrás de las miniaturas |
| Línea | `#2F2F33` | `#D3D3D9` | `#3A3230` | Bordes de tarjetas |
| Contorno | `#4B4B51` | `#A9A9B1` | `#514744` | Bordes de botones |
| Texto | `#F5F5F7` | `#18181B` | `#FFF1EC` | Texto principal |
| Texto suave | `#A8A8AE` | `#595960` | `#B3A7A3` | Texto secundario |

- El naranja de los botones es igual en los tres. En Claro, los bordes y los iconos usan
  `#D63A17`, porque el naranja se pierde sobre blanco.
- La vista del escenario es oscura en todos (`#0A0A0C`): representa la pantalla del stream.

### Estados

| Nombre | Oscuros | Claro | Uso |
| --- | --- | --- | --- |
| Verde | `#8FD6A8` | `#1A7A40` | Conectado, hablando |
| Amarillo | `#F2C14E` | `#A86F00` | Aviso, esperando |
| Rosa | `#FF7D94` | `#C4284A` | Error. No es naranja, para no confundirse con la marca |

### Contraste

El mínimo para texto normal es 4,5. Para bordes e iconos, 3.

| Texto | Fondo | Contraste | |
| --- | --- | --- | --- |
| Tinta | Naranja | 5,7 | Sí |
| Texto | Fondo | 18,1 Negro, 16,1 Claro, 17,0 Rojizo | Sí |
| Texto suave | Superficie | 7,7 Negro, 6,9 Claro, 7,4 Rojizo | Sí |
| Naranja | Fondo | 6,2 Negro, 5,9 Rojizo | Sí |
| Naranja | Fondo Claro o crema | 2,9 | **No** para texto. Solo para la marca y botones |
| Blanco | Naranja | 3,2 | **No.** Sobre naranja, siempre tinta |

## Tipografía

| Fuente | Peso | Uso |
| --- | --- | --- |
| Bricolage Grotesque | 800 | Solo el nombre Loudroom |
| Bricolage Grotesque | 700 | Títulos. Página 32 px, tarjeta 17 px |
| Segoe UI Variable Text | 400 y 600 | Texto y botones. Base 14 px, etiquetas 12 px |
| Consolas | 400 | Código |

- En tamaños grandes, junta un poco las letras: -0,8 px a 32 px.
- Bricolage Grotesque es libre, con licencia SIL Open Font License 1.1. Está en
  [`ui/fonts`](../ui/fonts) y viaja dentro de la app. Al distribuir la app hay que incluir
  también [`OFL.txt`](../ui/fonts/OFL.txt).

## Formas

- Esquinas: 12 px en tarjetas, 6 px en botones y campos.
- Colores planos. Sin degradados, sombras ni marcos dobles.
- Un solo botón naranja por vista: la acción principal.
- Iconos de línea de 1,8 px con puntas redondas, en un cuadro de 24 px.

## Cómo habla

- La app habla español, inglés y portugués de Brasil. Un texto nuevo se escribe en los tres.
- En español simple, de tú y directo: "Elige una imagen", no "Proceda a seleccionar".
- Los botones dicen lo que hacen: "Guardar y conectar", no "Aceptar".
- Los errores dicen qué pasó y qué hacer, sin culpar a nadie.

## Dónde vive en el código

- Colores, letras y esquinas: [`ui/theme.slint`](../ui/theme.slint).
- Logo e iconos de la app: [`ui/brand`](../ui/brand).

Si cambias un valor en un lado, cámbialo también en esta guía.
