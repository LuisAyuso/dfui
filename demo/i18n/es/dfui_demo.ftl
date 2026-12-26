# The header and the tabs
dark-mode = Modo oscuro
page-basics = Básico
page-controls = Controles
page-overlays = Superposiciones
page-motion = Movimiento
page-cards = Tarjetas
page-async = Asíncrono
page-images = Imágenes

# Used on several pages
buttons = Botones
close = Cerrar
cancel = Cancelar
delete = Eliminar
loading = Cargando…
size-small = Pequeño
size-medium = Mediano
size-large = Grande

# Basics
text-input = Campo de texto
your-name = Tu nombre
hi = ¡Hola!
hi-name = ¡Hola, { $name }!
password = Contraseña
notes = Notas, varias líneas
wrapping-row = Fila con salto de línea
chip-number = chip { $n }
fonts = Tipografías
font-regular = Normal
font-bold = Negrita
font-italic = Cursiva
font-bold-italic = Negrita cursiva
about-shapes = Las formas son campos de distancia y las letras se calculan a partir de sus contornos, así que ambas se ven nítidas a cualquier tamaño. Cambia el tamaño de la ventana para ver cómo se reorganiza el diseño flex y cómo este párrafo acaba en puntos suspensivos cuando necesita más de tres líneas.

# Controls
controls-intro = Tab y Mayús+Tab mueven el foco, Intro o Espacio pulsan, y las flechas cambian los deslizadores y los segmentos.
button-primary = Principal
button-flat = Plano
button-disabled = Desactivado
reset-count = Pone el contador a cero
clicks = { $n ->
    [one] { $n } clic
   *[other] { $n } clics
}
chips-section = Chips, icono e insignia
filter-all = Todos
filter-unread = No leídos
filter-starred = Destacados
label = Etiqueta
inbox = Recibidos
switches-section = Interruptor, casilla y deslizador
wifi = Wifi
gift-wrap = Envolver para regalo
volume = Volumen { $n }
progress-section = Progreso (sigue al volumen)
radio-section = Botones de opción
pickers-section = Segmentos y lista desplegable
range-day = Día
range-week = Semana
range-month = Mes
fruit-apple = Manzana
fruit-pear = Pera
fruit-plum = Ciruela
number-section = Campo numérico
players = { $n ->
    [one] { $n } jugador, 16 como máximo
   *[other] { $n } jugadores, 16 como máximo
}

# Overlays
over-window = Sobre la ventana
over-part = Sobre una parte de la página
messages = Mensajes
dialog = Diálogo
dialog-title = Un diálogo
drawer = Cajón
drawer-title = Un cajón
bottom-sheet = Hoja inferior
bottom-sheet-title = Una hoja inferior
delete-more = Eliminar…
delete-title = ¿Eliminarlo?
delete-body = Esta acción no se puede deshacer.
deleted = Eliminado
snackbar = Aviso breve
snackbar-action = Con una acción
saved = Guardado
archived = Archivado
undo = Deshacer
hover-me = Pasa el ratón
tooltip = Una ayuda, para el ratón
side-panel = Panel lateral
details = Detalles

# Motion
morphs = Transformaciones y aceleración
pause = Pausar
resume = Reanudar
opacity = Opacidad
show = Mostrar
dim = Atenuar
fades = Pasa gradualmente a otra opacidad
type-character = Escribe un carácter

# Cards
view-list = Lista
view-table = Tabla
view-tree = Árbol
add = Añadir
shuffle = Mezclar
column-name = Nombre
column-size = Tamaño
kilobytes = { $n } kB
group = { $name } ({ $n })
item = { $word } { $n }
word-amber = Ámbar
word-birch = Abedul
word-cobalt = Cobalto
word-dune = Duna
word-ember = Brasa
word-fjord = Fiordo
word-garnet = Granate
word-haze = Bruma
card = Tarjeta { $n }
card-text = Caja redondeada como campo de distancia, con borde y sombra suave. Que este texto se vea depende del estado local del widget, sin enviar mensajes a la aplicación.
more = más
less = menos

# Async
background-job = Tarea en segundo plano
start-job = Iniciar tarea
restart-job = Reiniciar tarea
job-intro = Un hilo en segundo plano envía una entrada cada 300 ms; un stream builder las recoge.
job-entry = Tarea { $run } · entrada { $n } · { $secs } s
job-running = En curso… { $n ->
    [one] { $n } entrada
   *[other] { $n } entradas
}
job-done = Terminado, { $n ->
    [one] { $n } entrada
   *[other] { $n } entradas
}

# Images
images-intro = Toca una foto para ver la animación: vuela desde su casilla hasta el centro, y vuelve cuando tocas fuera de ella.
load-failed = No se pudo cargar: { $error }

# The edit menu of text fields
edit-cut = Cortar
edit-copy = Copiar
edit-paste = Pegar
edit-select-all = Seleccionar todo
