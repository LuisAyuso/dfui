# The header and the tabs
dark-mode = الوضع الداكن
page-basics = الأساسيات
page-controls = عناصر التحكم
page-overlays = النوافذ
page-motion = الحركة
page-cards = البطاقات
page-async = المهام
page-images = الصور

# Used on several pages
buttons = الأزرار
close = إغلاق
cancel = إلغاء
delete = حذف
loading = جارٍ التحميل…
size-small = صغير
size-medium = متوسط
size-large = كبير

# Basics
text-input = إدخال النص
your-name = اسمك
hi = مرحبًا!
hi-name = مرحبًا، { $name }!
password = كلمة المرور
notes = ملاحظات، عدة أسطر
wrapping-row = صف متعدد الأسطر
chip-number = شارة { $n }
fonts = الخطوط
font-regular = عادي
font-bold = عريض
font-italic = مائل
font-bold-italic = عريض مائل
about-shapes = الأشكال حقول مسافات، والحروف تُحسب من حدودها الخارجية مباشرة، فيبقى كلاهما واضحًا بأي حجم. غيّر حجم النافذة لترى كيف يُعاد ترتيب التخطيط المرن، وكيف تنتهي هذه الفقرة بعلامة حذف عندما تحتاج إلى أكثر من ثلاثة أسطر.

# Controls
controls-intro = ينقل Tab وShift+Tab التركيز، ويضغط Enter أو مفتاح المسافة على الزر، وتغيّر الأسهم أشرطة التمرير والمقاطع.
button-primary = أساسي
button-flat = مسطح
button-disabled = معطّل
reset-count = يصفّر العدّاد
clicks = { $n ->
    [zero] لا نقرات
    [one] نقرة واحدة
    [two] نقرتان
    [few] { $n } نقرات
    [many] { $n } نقرة
   *[other] { $n } نقرة
}
chips-section = الشارات والأيقونة والعدّاد
filter-all = الكل
filter-unread = غير مقروء
filter-starred = مميز بنجمة
label = تسمية
inbox = الوارد
switches-section = المفتاح ومربع الاختيار وشريط التمرير
wifi = واي فاي
gift-wrap = تغليف كهدية
volume = الصوت { $n }
progress-section = التقدم (يتبع مستوى الصوت)
radio-section = أزرار الاختيار
pickers-section = المقاطع والقائمة المنسدلة
range-day = يوم
range-week = أسبوع
range-month = شهر
fruit-apple = تفاح
fruit-pear = كمثرى
fruit-plum = برقوق
number-section = إدخال رقم
players = { $n ->
    [zero] لا لاعبين، بحد أقصى 16
    [one] لاعب واحد، بحد أقصى 16
    [two] لاعبان، بحد أقصى 16
    [few] { $n } لاعبين، بحد أقصى 16
    [many] { $n } لاعبًا، بحد أقصى 16
   *[other] { $n } لاعب، بحد أقصى 16
}

# Overlays
over-window = فوق النافذة
over-part = فوق جزء من الصفحة
messages = الرسائل
dialog = مربع حوار
dialog-title = هذا مربع حوار
drawer = درج
drawer-title = هذا درج
bottom-sheet = لوحة سفلية
bottom-sheet-title = هذه لوحة سفلية
delete-more = حذف…
delete-title = هل تريد الحذف؟
delete-body = لا يمكن التراجع عن هذا الإجراء.
deleted = تم الحذف
snackbar = إشعار قصير
snackbar-action = مع إجراء
saved = تم الحفظ
archived = تمت الأرشفة
undo = تراجع
hover-me = مرّر المؤشر هنا
tooltip = تلميح للفأرة
side-panel = لوحة جانبية
details = التفاصيل

# Motion
morphs = تحوّل الأشكال وتسارع الحركة
pause = إيقاف مؤقت
resume = استئناف
opacity = الشفافية
show = إظهار
dim = تعتيم
fades = ينتقل تدريجيًا إلى شفافية جديدة
type-character = اكتب حرفًا

# Cards
view-list = قائمة
view-table = جدول
view-tree = شجرة
add = إضافة
shuffle = خلط
column-name = الاسم
column-size = الحجم
kilobytes = { $n } ك.ب
group = { $name } ({ $n })
item = { $word } { $n }
word-amber = كهرمان
word-birch = بتولا
word-cobalt = كوبالت
word-dune = كثيب
word-ember = جمرة
word-fjord = مضيق
word-garnet = عقيق
word-haze = ضباب
card = بطاقة { $n }
card-text = مربع مستدير الزوايا مرسوم كحقل مسافات، بإطار وظل ناعم. ظهور هذا النص محفوظ في الحالة المحلية للعنصر، دون إرسال رسالة إلى التطبيق.
more = المزيد
less = أقل

# Async
background-job = مهمة في الخلفية
start-job = بدء المهمة
restart-job = إعادة تشغيل المهمة
job-intro = يرسل خيط في الخلفية إدخالًا كل 300 ملّي ثانية، ويجمعها stream builder.
job-entry = مهمة { $run } · إدخال { $n } · { $secs } ث
job-running = قيد التشغيل… { $n ->
    [zero] لا إدخالات
    [one] إدخال واحد
    [two] إدخالان
    [few] { $n } إدخالات
    [many] { $n } إدخالًا
   *[other] { $n } إدخال
}
job-done = اكتملت، { $n ->
    [zero] لا إدخالات
    [one] إدخال واحد
    [two] إدخالان
    [few] { $n } إدخالات
    [many] { $n } إدخالًا
   *[other] { $n } إدخال
}

# Images
images-intro = اضغط على صورة لترى الحركة: تطير من مكانها إلى الوسط، وتعود عندما تضغط خارجها.
load-failed = تعذّر التحميل: { $error }

# The edit menu of text fields
edit-cut = قص
edit-copy = نسخ
edit-paste = لصق
edit-select-all = تحديد الكل
