# Breeze Browser

متصفح ويندوز بواجهة عربية وإنجليزية، مبني بلغة Rust ويستخدم Microsoft Edge WebView2. إصدار تجريبي مستقل.

**[تحميل المثبّت لويندوز x64](https://github.com/Iq0om/Breeze-Browser/releases/download/v0.9.11/Breeze-Setup-0.9.11-x64.exe)** · [النسخة المحمولة وبصمات الملفات](https://github.com/Iq0om/Breeze-Browser/releases/tag/v0.9.11)

## خصوصية ملفات الارتباط في 0.9.10

يقيّد Breeze ملفات ارتباط الطرف الثالث غير المقسّمة في التصفّح العادي والخاص، من دون حذف بيانات المواقع أو تغيير مسار الملف الشخصي. قد تحتاج إلى فتح موقع تسجيل الدخول مباشرة إذا تعذّر تسجيل الدخول داخل إطار مضمّن. لا يُضمن استمرار الجلسات المؤقتة أو المنتهية الصلاحية. أغلق جميع نوافذ Breeze القديمة ثم افتح الإصدار الجديد لتطبيق الإعداد.

يعتمد هذا السلوك على دعم WebView2 لخيار Chromium التجريبي --test-third-party-cookie-phaseout. اختُبر على WebView2 159.0.4402.78 باستخدام موقعين محليين وملف مستخدم مؤقت. لإعادة الاختبار على ويندوز بعد تجهيز WebView2Loader.dll شغّل cargo test --release --locked --bin breeze cookie_sessions -- --ignored --nocapture.

## حماية بيانات Breeze

يشفّر Breeze سجلّه المحلي باستخدام Windows DPAPI لحساب ويندوز الحالي. أغلق النسخ القديمة قبل فتح التحديث. عند الترحيل يقرأ السجل القديم ويختبر فك تشفير الملف الجديد قبل إزالة الملف النصي. إذا ظهر تنبيه تعذّر الترحيل فقد تبقى النسخة القديمة. حذف الملف لا يمحو النسخ الاحتياطية.

تُحمى روابط الاستعادة عند إعادة التشغيل من 0.9.7 إلى إصدار لاحق. لا يستعيد Breeze التبويبات الخاصة. يدير WebView2 ملفات الارتباط وبيانات المواقع بشكل مستقل. مسح قائمة Breeze لا يسجّل خروجك من المواقع. لا يشمل هذا التشفير المفضلة وقائمة القراءة، ولا يحمي من برنامج يعمل بصلاحيات حسابك.

## المظهر

تعرض صفحة التبويب الجديد الساعة بتوقيت الرياض بنظام 12 ساعة مع ص وم. من القائمة ☰ اختر «خط الواجهة» لمعاينة ستة خطوط بالعربية والإنجليزية. يطبّق Breeze اختيارك فورًا ويحفظه دون تغيير خطوط المواقع. اختر العربية أو English من صف اللغة في القائمة.

افتح قائمة ☰ واختر فاتح أو داكن أو حسب النظام من صف المظهر. يُحفظ اختيارك محليًا. يتبع الخيار الافتراضي مظهر تطبيقات ويندوز. تستجيب المواقع التي تدعم تفضيل الألوان لهذا الاختيار.

## اختصار شريط المهام

من الإصدار 0.9.4 يستخدم المثبّت مشغّلًا ثابتًا باسم BreezeLauncher.exe يفتح النسخة المثبّتة المحددة في current.txt. عند التحديث يحاول المثبّت نقل اختصارات شريط المهام التي تشير إلى إصدارات Breeze داخل مجلد التثبيت نفسه. لا يثبّت أيقونة جديدة على شريط المهام. افتح المتصفح مرة أخرى لاستخدام النسخة المحدّثة. النسخة المحمولة مستقلة.

## شريط المفضلة

احفظ الصفحة بالنجمة أو Ctrl+D. اضغط على الموقع لفتحه، أو استخدم زر الفأرة الأوسط لفتحه في تبويب جديد. انقر بالزر الأيمن لنقله إلى البداية أو إزالته. افتح جميع الروابط من أيقونة المجلد. يُخفي Ctrl+Shift+B الشريط أو يُظهره. لا يظهر الشريط في التصفح الخاص.

## شريط العنوان

استخدم Ctrl+L للانتقال إلى شريط العنوان. اضغط Ctrl+A لتحديد الكل، وCtrl+C للنسخ، وCtrl+X للقص، وCtrl+V للصق. تتوفر الأوامر كذلك بالنقر بزر الفأرة الأيمن داخل الحقل.

## حول Breeze

من قائمة ☰ اختر «حول Breeze» لمعرفة الإصدار والفحص اليدوي. بعد تثبيت تحديث موثّق يظهر زر إعادة التشغيل. احفظ عملك قبل التأكيد، إذ يستعيد المتصفح روابط صفحات الويب العادية القابلة لإعادة الفتح فقط، دون التبويبات الخاصة والنماذج والملفات المحلية.

## التحديث التلقائي

ثبّت 0.9.11 مرة واحدة للانتقال من 0.8.x. تتحقق النسخة المثبتة من آخر إصدار مستقر على GitHub عند التشغيل وكل ست ساعات أثناء الاستخدام. تتحقق من توقيع خاص بتحديثات Breeze ثم تثبت الإصدار لحسابك في الخلفية. افتح المتصفح من الاختصار المحدّث لتشغيله. النسخة المحمولة لا تتحدث تلقائيًا. توقيع التحديث مستقل عن شهادة ناشر ويندوز.

Release maintainers must run ./sign-update.ps1 after packaging and upload the matching .exe.sig alongside the installer before publishing a stable vMAJOR.MINOR.PATCH release. The signing key stays in the original Windows user CNG store. Keep access to this machine and account. Losing the key requires manual migration.

## المتصفح الافتراضي

من قائمة ☰ اختر «تعيين Breeze متصفحًا افتراضيًا» ثم اضغط «تعيين كافتراضي» في إعدادات ويندوز، أو اختر Breeze لروابط HTTP وHTTPS وملفات HTM وHTML. يلزم تثبيت البرنامج باستخدام EXE.

## التثبيت

1. استخدم Windows 10 أو 11 بمعمارية x64 مع [WebView2 Evergreen](https://developer.microsoft.com/microsoft-edge/webview2/).
2. قارن بصمة الملف مع SHA256SUMS.txt في صفحة الإصدار. البرنامج والمثبّت غير موقّعين بشهادة ناشر.
3. شغّل المثبّت لحسابك الحالي، أو فك ضغط الحزمة المحمولة وشغّل Breeze.exe مع إبقاء WebView2Loader.dll بجانبه.

يُحفظ ملف المستخدم في `%LOCALAPPDATA%\Breeze` حتى مع النسخة المحمولة. إزالة التطبيق لا تحذف ملف المستخدم. لا تحتاج لتغيير المتصفح الافتراضي.

## المزايا والخصوصية

- بحث عبر DuckDuckGo وBrave Search وGoogle. الخيار الافتراضي DuckDuckGo.
- حجب طلبات وإخفاء عناصر عبر adblock-rust وEasyList وEasyPrivacy. يتحقق المتصفح من تحديث القوائم تلقائيًا. قد تظهر إعلانات خصوصًا إذا تغيرت المواقع أو دُمج الإعلان في المحتوى.
- تعليق التبويبات الخاملة. التوفير المكثّف اختياري وقد يؤدي لإعادة تحميل الصفحة وفقدان حالتها.
- تصفح خاص وسجل قابل للبحث ومفضلة وقائمة قراءة. التصفح الخاص لا يوفر إخفاء الهوية على الشبكة.
- دعم جزئي لإضافات Manifest V3 المتوافقة مع WebView2. راجع الصلاحيات قبل التثبيت. بعض وظائف كروم الأصلية غير متاحة.
- تكامل اختياري مع [Mister Download Manager](https://misterdownloadmanager.com/) إذا كان مثبّتًا بشكل منفصل. قد تُرسل روابط التنزيل إلى التطبيق المحلي تلقائيًا. يمكنك إيقاف الالتقاط من قائمته. خيارات الفيديو تعتمد على أدوات MDM. نزّل فقط ما لديك حق تنزيله.

| الاختصار | الوظيفة |
| --- | --- |
| Ctrl + L | شريط العنوان |
| Ctrl + H | البحث في السجل |
| Ctrl + Shift + N | تبويب خاص |
| Ctrl + Shift + T | إعادة فتح تبويب عادي مغلق |
| Ctrl + Shift + D | حفظ أو إزالة صفحة من قائمة القراءة |
| Ctrl + Shift + A | التبويبات المفتوحة |
| F11 | ملء الشاشة |

## Build from source

Use Windows x64 with [Rustup](https://rustup.rs/), w64devkit (GCC, windres, makensis), PowerShell 7, Node.js 22 and WebView2 Evergreen. Make sure w64devkit and Node are on PATH. In the repository root run

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --component clippy,rustfmt
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
./package.ps1
```

Outputs are under dist. Tests use local fixtures. For issues please include Windows and WebView2 versions and steps to reproduce. Remove private URLs, personal details and session data.

## Components

Breeze is independent of Brave, Microsoft and MDM. See THIRD-PARTY.txt for notices. EasyList and EasyPrivacy are by [The EasyList authors](https://easylist.to/) under [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). Breeze compiles them to an internal filter format. The adblock crate remains under MPL 2.0. No permission to relicense third-party components is implied.
