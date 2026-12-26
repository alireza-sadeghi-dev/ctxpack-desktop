# ctxpack

<p align="center"><a href="README.md">Read this guide in English</a></p>

<div dir="rtl">

<p align="center"><img src="docs/notice-fa.svg" width="720" alt="این پروژه به طور کامل با هوش مصنوعی و با کمترین دخالت انسانی ساخته شده است. مسئولیت استفاده از آن بر عهده خود شماست."></p>

ctxpack یک برنامه دسکتاپ برای Windows و Linux است. فایل‌ها را از یک یا چند پوشه محلی یا WSL انتخاب می‌کند و آن‌ها را در یک متن Markdown یا XML برای چسباندن در چت هوش مصنوعی بسته‌بندی می‌کند. وقتی می‌خواهید مجموعه‌ای مشخص از فایل‌های پروژه را بدون آپلود کل پوشه به سرویس هوش مصنوعی بفرستید، از آن استفاده کنید.

</div>

![ctxpack window](docs/screenshot.png)

<div dir="rtl">

## دانلود و اجرا

فایل‌های اجرایی آماده در [GitHub Releases](https://github.com/alireza-sadeghi-dev/ctxpack-desktop/releases) در دسترس هستند. هر نسخه شامل این‌هاست: `ctxpack-v<version>-windows-x86_64.zip` (شامل `ctxpack.exe`، `ctxpack-cli.exe` و `LICENSE`)، `ctxpack-v<version>-linux-x86_64.tar.gz` (شامل `ctxpack`، `ctxpack-cli` و `LICENSE`) و `SHA256SUMS`.

پیش‌نیازها: Windows x86_64 (برای پوشه‌های WSL باید WSL با یک توزیع Linux نصب باشد)، یا Linux x86_64 با میزکار گرافیکی. فایل اجرایی Linux ممکن است به نسخه جدید glibc نیاز داشته باشد.

فایل‌های اجرایی امضای دیجیتال ندارند. اگر می‌خواهید، checksum آرشیو را با `SHA256SUMS` بررسی کنید یا [از منبع بسازید](DEVELOPMENT.md).

### Windows

1. فایل `ctxpack-v<version>-windows-x86_64.zip` را از [GitHub Releases](https://github.com/alireza-sadeghi-dev/ctxpack-desktop/releases) دانلود کنید.
2. فایل zip را استخراج کنید.
3. روی `ctxpack.exe` دوبار کلیک کنید. اگر Windows SmartScreen هشدار داد، روی **More info** > **Run anyway** کلیک کنید.

### Linux

</div>

```
tar -xzf ctxpack-v<version>-linux-x86_64.tar.gz
./ctxpack <path>...
```

<div dir="rtl">

بدون آرگومان، آخرین workspace بازیابی می‌شود. با دادن پوشه‌ها، workspace با همان پوشه‌ها شروع می‌شود.

## شروع سریع: از پوشه WSL تا نتیجه آماده برای چسباندن

1. در Windows برنامه `ctxpack.exe` (یا در Linux برنامه `./ctxpack`) را اجرا کنید.
2. در Windows توزیع را در کادر توزیع بالای سمت چپ انتخاب کنید. توزیع پیش‌فرض هنگام شروع انتخاب شده است.
3. یک پوشه WSL اضافه کنید: در کادر مسیر عبارت `/home/<user>/<project>` یا `~/<project>` را تایپ کنید و Enter بزنید، یا مسیر `\\wsl.localhost\<Distro>\home\<user>\<project>` را وارد کنید. همچنین می‌توانید `Add folders…` را بزنید، از `Recent` استفاده کنید، یا در Windows پوشه را از Explorer رها کنید.
4. پوشه‌ها را باز کنید و فایل‌ها یا پوشه‌ها را تیک بزنید. تیک پوشه فایل‌های قابل‌انتخاب آن را انتخاب می‌کند، اما فایل‌های secret، ignored، binary یا بیش از حد بزرگ را نه. فایل‌های جدید در پوشه تیک‌خورده پس از `Refresh` وارد می‌شوند.
5. اختیاری: با `Filter` محدود کنید، با `Git changed` فایل‌های تغییرکرده را انتخاب کنید، با `Show ignored` فایل‌های ignored را ببینید و `Task` را بنویسید.
6. قالب را در کادر قالب (`Format`) روی `Markdown` یا `XML` بگذارید.
7. روی `Copy` بزنید یا Ctrl+Enter را بزنید و نتیجه را در چت هوش مصنوعی بچسبانید. `Save…` یا Ctrl+S آن را در فایل می‌نویسد. پیش از چسباندن در سرویس هوش مصنوعی، خروجی را بررسی کنید.

## ویژگی‌ها

- چند پوشه ریشه، محلی یا WSL، حتی از توزیع‌های مختلف. برچسب‌ها از نام پوشه ساخته می‌شوند. افزودن پوشه‌ای که با ریشه موجود هم‌پوشانی دارد رد می‌شود.
- پوشه‌های WSL داخل خود توزیع فهرست و خوانده می‌شوند، نه از طریق `\\wsl.localhost`.
- قواعد `.gitignore` تودرتو؛ `Show ignored` فایل‌های ignored را کم‌رنگ نشان می‌دهد. فایل‌های binary و فایل‌های بزرگ‌تر از 256 KB به طور پیش‌فرض کم‌رنگ‌اند و قابل انتخاب نیستند.
- چک‌باکس سه‌حالته پوشه‌ها؛ `All` و `None` روی فایل‌های قابل‌مشاهده عمل می‌کنند. `Filter` زیررشته‌های نام پوشه و مسیر را بدون حساسیت به حروف بزرگ و کوچک تطبیق می‌دهد و عبارت‌های جداشده با فاصله با AND ترکیب می‌شوند. `Git changed` فایل‌های تغییرکرده و untracked را در هر ریشه Git انتخاب می‌کند؛ ریشه‌های بدون مخزن نادیده گرفته می‌شوند و نامشان در خط وضعیت می‌آید.
- پیش‌نمایش فقط‌خواندنی فایل دارای فوکوس (۵۰۰ خط یا ۶۴ KB اول)، با جایگزین کردن خطوط حاوی secret. برای فوکوس و پیش‌نمایش روی نام فایل کلیک کنید؛ برای باز یا بسته کردن فقط همان پوشه روی فلش پوشه کلیک کنید یا روی نام پوشه دوبار کلیک کنید.
- خروجی Markdown یا XML با درخت، ورودی‌های فایل، fenceهای امن برای backtickهای داخل فایل‌ها و Task اختیاری. تخمین توکن با `≈` نمایش داده می‌شود و بیش از بودجه (پیش‌فرض 100,000) قرمز می‌شود.
- پیش‌تنظیم‌ها (`Preset`، شامل workspace، task و format)، حداکثر ۱۰ پوشه `recent` و `workspace` جاری که خودکار ذخیره می‌شود. `Clear` workspace را خالی می‌کند اما `recent`ها و `preset`ها می‌مانند.
- دکمه‌های `Remove` پوشه را فقط از workspace حذف می‌کنند، هرگز از دیسک. `Refresh` دوباره اسکن می‌کند و انتخاب را نگه می‌دارد. در Windows می‌توانید پوشه را از Explorer رها کنید.

## فایل‌های secret

- فایل‌های secret با نام یا مسیر (مثلاً `.env`، `.npmrc`، `.aws/credentials`، `*.pem`، `id_rsa*`) یا با محتوا (کلید خصوصی، انتساب token یا password، tokenهای prefixed یا با آنتروپی بالا) نشان `secret` می‌گیرند.
- تیک پوشه، `All`، `Git changed` و سایر عمل‌های گروهی هرگز فایل‌های secret یا ignored را انتخاب نمی‌کنند. فقط تیک زدن خود فایل آن را انتخاب می‌کند.
- فایل‌های content-secret نشان `secret` می‌گیرند؛ در پیش‌نمایش و خروجی، خطوط منطبق با `[REDACTED: possible secret]` جایگزین می‌شوند (پیش‌نمایش در بالا `[possible secret content redacted]` را اضافه می‌کند). Copy و Save فایل‌های جایگزین‌شده یا skipped را در خط وضعیت فهرست می‌کنند. فایل‌های path-secret جایگزین نمی‌شوند مگر اینکه محتوایشان هم با الگوی secret محتوا تطبیق کند.
- `workspace`ها و `preset`های بازیابی‌شده انتخاب‌های secret، ignored، missing یا غیرقابل‌انتخاب را حذف می‌کنند. دستور `pack` در CLI فایل‌های content-secret را رد می‌کند و نامشان را می‌گوید.

## کلیدهای میانبر

| کلید | کار |
|---|---|
| Up / Down | حرکت فوکوس |
| Left / Right | بستن یا باز کردن پوشه دارای فوکوس |
| Space | تغییر انتخاب ردیف دارای فوکوس |
| Delete | حذف ریشه دارای فوکوس از workspace |
| F5 | تازه‌سازی همه ریشه‌ها |
| Ctrl+F | فوکوس روی فیلتر |
| Ctrl+Enter | کپی متن بسته‌بندی‌شده |
| Ctrl+S | ذخیره در فایل |
| Ctrl+O | باز کردن `Add folders…` |
| Enter در کادر مسیر | افزودن پوشه تایپ‌شده |

## نمونه‌های CLI

در Windows از `ctxpack-cli.exe` و در Linux از `ctxpack-cli` استفاده کنید.

</div>

```
ctxpack-cli --help
ctxpack-cli distros
ctxpack-cli pack <path>...
ctxpack-cli pack <path>... --format xml -o <output>.xml
ctxpack-cli pack --preset <name> --format md -o <output>.md
ctxpack-cli selftest-wsl --distro <distro>
```

<div dir="rtl">

`distros` توزیع‌های WSL را فهرست می‌کند (`*` توزیع پیش‌فرض را نشان می‌دهد). `pack` بدون `--preset` همه فایل‌های متنی قابل‌انتخاب، غیر ignored و غیر secret را انتخاب می‌کند و در stdout یا `-o` می‌نویسد. `--format` مقدار `md` یا `xml` می‌پذیرد. `--preset` از انتخاب، task و قالب ذخیره‌شده استفاده می‌کند؛ `--format` قالب ذخیره‌شده را بازنویسی می‌کند. انتخاب‌های secret، ignored، missing یا غیرقابل‌انتخاب با هشدار حذف می‌شوند و فایل‌های content-secret به عنوان skipped گزارش می‌شوند. مشکلات در stderr چاپ می‌شوند. `selftest-wsl` دسترسی WSL را بررسی می‌کند، اگر `--distro` داده نشود از توزیع پیش‌فرض استفاده می‌کند و `PASS` یا `FAIL` چاپ می‌کند.

## فایل تنظیمات

فایل تنظیمات `ctxpack/config.json` در پوشه تنظیمات کاربر است: در Linux مسیر `$XDG_CONFIG_HOME/ctxpack/config.json` (یا `~/.config/ctxpack/config.json`) و در Windows مسیر `%APPDATA%\ctxpack\config.json`.

این فایل `settings.excluded_dirs` (پیش‌فرض `.git`، `node_modules`، `target`، `.venv`، `__pycache__`)، `settings.max_file_kb` (پیش‌فرض 256)، `settings.token_budget` (پیش‌فرض 100000)، حداکثر ۱۰ پوشه `recent`، `workspace` ذخیره‌شده خودکار و `presets` نام‌دار را نگه می‌دارد. صفحه تنظیمات وجود ندارد؛ فایل را وقتی برنامه بسته است ویرایش کنید. نوشتن به‌صورت اتمی انجام می‌شود. فایل خراب به `config.json.bak` تغییر نام می‌یابد و برنامه با پیش‌فرض‌ها شروع می‌شود.

## رفع اشکال

- ردیف پوشه `root is not accessible` یا خطا نشان می‌دهد -> `ctxpack-cli distros`، نام توزیع و وجود مسیر داخل WSL را بررسی کنید. ریشه‌های دیگر همچنان اسکن می‌شوند.
- مسیر `/home/...` در Windows به مسیر محلی تبدیل می‌شود -> ابتدا توزیع را در کادر توزیع بالای سمت چپ انتخاب کنید، یا از مسیر `\\wsl.localhost\<Distro>\...` استفاده کنید.
- وضعیت `folder overlaps existing root` را می‌گوید -> ریشه تکراری یا دربرگیرنده را حذف کنید، یا پوشه‌ای بیرون از ریشه‌های موجود اضافه کنید.
- فایل‌ها در درخت نیستند -> `Show ignored` را تیک بزنید؛ پوشه‌های excluded را بررسی کنید؛ فایل‌های کم‌رنگ `binary` یا `large` قابل انتخاب نیستند؛ `settings.max_file_kb` را در فایل تنظیمات بالا ببرید.
- وضعیت یا stderr نام `skipped (contains NUL)`، `skipped (invalid UTF-8)`، `missing` یا `possible secret content redacted` را می‌آورد -> Copy و Save فایل‌ها را از نو می‌خوانند؛ فایل نام‌برده بایت NUL دارد، UTF-8 نیست، جابه‌جا شده، یا خطوط شبیه secret آن پاک‌سازی شده‌اند.
- شمارش توکن قرمز است -> فایل‌های کمتری انتخاب کنید یا `settings.token_budget` را در `config.json` بالا ببرید.
- Copy از در دسترس نبودن clipboard یا خطای clipboard می‌گوید -> دوباره تلاش کنید، یا با `Save…` خروجی را در فایل بنویسید. وضعیت `Save failed` یا `cannot write` را می‌گوید -> مسیر خروجی قابل‌نوشتن انتخاب کنید.
- `Git changed` یک ریشه را رد کرد -> ریشه مخزن Git را انتخاب کنید، یا در آن پوشه Git راه‌اندازی کنید.
- فایل تنظیمات بازنشانی شد -> `config.json` خراب به `config.json.bak` منتقل شده است؛ آن را بررسی یا حذف کنید و برنامه را دوباره اجرا کنید.
- فایل اجرایی Linux با خطای نسخه GLIBC از کار می‌افتد -> روی دستگاه خودتان از منبع بسازید؛ [DEVELOPMENT.md](DEVELOPMENT.md) را ببینید.

**هشدار:** پیش از چسباندن خروجی در سرویس هوش مصنوعی آن را بررسی کنید. تشخیص secret بر الگو تکیه دارد و ممکن است چیزی را از دست بدهد.

## مجوز

ctxpack تحت مجوز MIT است، Copyright (c) 2026 Alireza Sadeghi. فایل [LICENSE](LICENSE) را ببینید. وابستگی‌ها مجوزهای خودشان را دارند. Slint `~1.19` تحت GPL-3.0-only، یا Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0، یا Slint Software License 3.0.5 ارائه می‌شود (مجوز اخیر به طرح مجوز پرداختی نیاز دارد). این برنامه از گزینه royalty-free استفاده می‌کند؛ شرط attribution آن نمایش `AboutSlint` در صفحه یا دیالوگ About، یا نشان attribution مربوط به Slint در یک صفحه عمومی وب است. این برنامه `AboutSlint` را در دیالوگ `About` نشان می‌دهد.

توسعه‌دهندگان: [DEVELOPMENT.md](DEVELOPMENT.md). مشخصات: [SPEC.md](SPEC.md). قواعد عامل: [AGENTS.md](AGENTS.md).

</div>
