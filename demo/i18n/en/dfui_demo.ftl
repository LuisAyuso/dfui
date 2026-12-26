# The header and the tabs
dark-mode = Dark mode
page-basics = Basics
page-controls = Controls
page-overlays = Overlays
page-motion = Motion
page-cards = Cards
page-async = Async
page-images = Images

# Used on several pages
buttons = Buttons
close = Close
cancel = Cancel
delete = Delete
loading = Loading…
size-small = Small
size-medium = Medium
size-large = Large

# Basics
text-input = Text input
your-name = Your name
hi = Hi!
hi-name = Hi, { $name }!
password = Password
notes = Notes, several lines
wrapping-row = Wrapping row
chip-number = chip { $n }
fonts = Fonts
font-regular = Regular
font-bold = Bold
font-italic = Italic
font-bold-italic = Bold italic
about-shapes = Shapes are distance fields and glyphs are evaluated from their outlines, so both stay crisp at any size. Resize the window to watch the flex layout reflow, and this paragraph end in an ellipsis once it needs more than three lines.

# Controls
controls-intro = Tab and Shift+Tab move the focus, Enter or Space presses, arrows change sliders and segments.
button-primary = Primary
button-flat = Flat
button-disabled = Disabled
reset-count = Resets the count
clicks = { $n ->
    [one] { $n } click
   *[other] { $n } clicks
}
chips-section = Chips, icon and badge
filter-all = All
filter-unread = Unread
filter-starred = Starred
label = Label
inbox = Inbox
switches-section = Toggle, checkbox and slider
wifi = Wi-Fi
gift-wrap = Gift wrap
volume = Volume { $n }
progress-section = Progress (follows the volume)
radio-section = Radio buttons
pickers-section = Segmented and dropdown
range-day = Day
range-week = Week
range-month = Month
fruit-apple = Apple
fruit-pear = Pear
fruit-plum = Plum
number-section = Number input
players = { $n ->
    [one] { $n } player, 16 at most
   *[other] { $n } players, 16 at most
}

# Overlays
over-window = Over the window
over-part = Over a part of the page
messages = Messages
dialog = Dialog
dialog-title = A dialog
drawer = Drawer
drawer-title = A drawer
bottom-sheet = Bottom sheet
bottom-sheet-title = A bottom sheet
delete-more = Delete…
delete-title = Delete it?
delete-body = This can't be undone.
deleted = Deleted
snackbar = Snackbar
snackbar-action = With an action
saved = Saved
archived = Archived
undo = Undo
hover-me = Hover me
tooltip = A tooltip, for a mouse
side-panel = Side panel
details = Details

# Motion
morphs = Morphs and easing
pause = Pause
resume = Resume
opacity = Opacity
show = Show
dim = Dim
fades = Fades to a new opacity
type-character = Type a character

# Cards
view-list = List
view-table = Table
view-tree = Tree
add = Add
shuffle = Shuffle
column-name = Name
column-size = Size
kilobytes = { $n } kB
group = { $name } ({ $n })
item = { $word } { $n }
word-amber = Amber
word-birch = Birch
word-cobalt = Cobalt
word-dune = Dune
word-ember = Ember
word-fjord = Fjord
word-garnet = Garnet
word-haze = Haze
card = Card { $n }
card-text = Rounded box SDF with border and soft shadow. This text lives in local widget state, toggled without an app message.
more = more
less = less

# Async
background-job = Background job
start-job = Start job
restart-job = Restart job
job-intro = A background thread sends an entry every 300 ms; a stream builder collects them.
job-entry = Job { $run } · entry { $n } · { $secs } s
job-running = Running… { $n ->
    [one] { $n } entry
   *[other] { $n } entries
}
job-done = Done, { $n ->
    [one] { $n } entry
   *[other] { $n } entries
}

# Images
images-intro = Tap a photo to see the hero animation: it flies from its tile to the middle, and back when you tap outside it.
load-failed = Couldn't load: { $error }

# The edit menu of text fields
edit-cut = Cut
edit-copy = Copy
edit-paste = Paste
edit-select-all = Select all
