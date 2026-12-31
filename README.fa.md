<img src="assets/banner.png" alt="RySRT — زیرنویس آفلاین ویدیو و صدا، دیکتیشن سراسری و ترجمه هوشمند" width="100%">

<div dir="rtl">

<h1 align="center"><img src="assets/logo.png" width="36" alt="لوگوی RySRT"> RySRT</h1>

<p align="center"><strong>زیرنویس زنده و آفلاین از میکروفون، تبدیل سریع ویدیو و صوت به زیرنویس، تایپ صوتی سراسری در کل ویندوز و ترجمه هوشمند پارت‌بندی‌شده SRT.</strong><br>اپلیکیشن بومی <strong>Rust + Slint</strong> برای ویندوز و لینوکس · ساخته‌شده با موتور <a href="https://github.com/dkaraush/tinyasr">tinyasr</a></p>

</div>

<p align="center">
<img src="https://img.shields.io/badge/%E2%9A%A1-Real--time-FF4D6D" alt="Real-time: متن هم‌گام با صحبت">
<img src="https://img.shields.io/badge/Rust-native-orange" alt="موتور بومی Rust">
<img src="https://img.shields.io/badge/UI-Slint-7C5CFF" alt="رابط کاربری Slint">
<img src="https://img.shields.io/badge/engine-tinyasr-blue" alt="موتور tinyasr">
<img src="https://img.shields.io/badge/license-GPL--3.0--or--later-green" alt="GPL-3.0-or-later">
</p>

<div dir="rtl">

**[English](README.md) | فارسی**

## ویدیوی معرفی

[![ویدیوی نمایش کارکرد RySRT و فناوری‌های به‌کاررفته](https://img.youtube.com/vi/99ebFfxcE_I/hqdefault.jpg)](https://youtu.be/99ebFfxcE_I)

برنامهٔ RySRT تشخیص گفتار را **۱۰۰٪ آفلاین و روی سیستم خودتان** با موتور بومی Rust ([tinyasr](https://github.com/dkaraush/tinyasr)) و بسته‌های مدل [TelegramMessenger/TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (بیش از ۳۸ زبان از جمله فارسی و انگلیسی) انجام می‌دهد. در زمان تبدیل گفتار یا دیکتیشن هیچ داده‌ای به سرور ارسال نمی‌شود.

## امکانات

- **تبدیل ویدیو و صوت به زیرنویس:**
  - پشتیبانی از `MP4`، `MKV`، `MOV`، `WebM`، `MP3`، `WAV`، `M4A`، `OGG`، `FLAC` و هر فرمتی که `ffmpeg` بخواند (همراه با انیمیشن Drag & Drop).
  - انتخاب دقیق فرمت خروجی: **`SRT`**، **`TXT`** یا هر دو (**`SRT + TXT`**).
  - پیشرفت زنده، **توقف موقت / ادامه** و **لغو (Cancel)** تمیز بدون نوشتن فایل ناقص روی دیسک.
  - نمایش کاور فایل صوتی/تصویری با **پخش صدا (`cpal`)** و **نمایش زنده زیرنویس هم‌گام با پخش**.
- **میکروفون زنده و دیکتیشن سراسری در کل سیستم:**
  - **صفحه میکروفون زنده:** نمایش متن قابل انتخاب (`TextEdit`)، دکمه **کپی همه**، **ذخیره SRT**، نمایشگر سطح صدا و پشتیبانی از همه فرمت‌های میکروفون (`F32`، `I16`، `U16`، `I32`).
  - **کلید میانبر دیکتیشن سراسری:** در هر برنامه‌ای کلید میانبر را بزنید (`Sticky` کلیک‌دار یا `Hold` نگه‌داشتن)؛ یک Pill شناور پایین-وسط صفحه متن را زنده نشان می‌دهد و در پایان متن را در **Clipboard** کپی و با `Ctrl+V` در محل نشانگر Paste می‌کند.
  - **System Tray:** با بستن پنجره اصلی، برنامه در کنار ساعت ویندوز فعال می‌ماند تا شورتکات صدا همیشه آماده باشد.
- **ترجمه پارت‌بندی‌شده زیرنویس (LLM):**
  - تنظیم `Base URL`، `API Token`، `Model` و `Target lang` در بخش **تنظیمات** — سازگار با سرویس‌های ابری OpenAI-compatible و مدل‌های آفلاین لوکال مثل Ollama.
  - انتخاب زبان مقصد در صفحه اصلی؛ پس از پایان تولید زیرنویس، دکمه اصلی به **ترجمه** تبدیل می‌شود (یا می‌توانید مستقیم فایل `.srt` بدهید).
  - تایم‌استمپ‌ها ۱۰۰٪ حفظ می‌شوند و در صورت خطای `429` / `5xx` / پاسخ خالی `200` تلاش مجدد خودکار انجام می‌شود.
- **منوی کلیک راست ویندوز (۲ گزینه):**
  - ثبت خودکار منوی ۲گزینه‌ای برای فایل‌های رسانه: **`Generate subtitles`** (با پنجره شناور پیشرفت `CompactCardWindow` و زبان قابل تنظیم در Settings) و **`Open in RySRT`**.
- **مدیریت مدل‌ها و مسیر مشترک:**
  - دانلود بیش از ۳۸ مدل رسمی و `silero_vad.onnx` با نمایش درصد دانلود در همه دراپ‌داون‌ها و امکان وارد کردن فایل `.tzf` دلخواه.
  - ذخیره مدل‌ها در `%LOCALAPPDATA%\RySRT\models` (ویندوز) یا `$XDG_DATA_HOME/RySRT/models` (لینوکس) تا با آپدیت نسخه پرتابل نیازی به دانلود مجدد نباشد.
- **رابط کاربری شیشه‌ای و دو زبانه (انگلیسی و فارسی RTL):**
  - پنجره قابل تغییر اندازه با تنظیم **شفافیت شیشه‌ای**، پوسته‌های **تیره / روشن / سیستم** و فارسی‌سازی کامل با چیدمان راست‌به‌چپ.

| صفحه اصلی | تنظیمات (فارسی) |
| --- | --- |
| <img src="assets/screenshots/video-dark-fa.png" alt="صفحه اصلی RySRT" width="100%"> | <img src="assets/screenshots/settings-dark-fa.png" alt="تنظیمات RySRT به فارسی" width="100%"> |

| مدل‌ها | تنظیمات (پوسته روشن) |
| --- | --- |
| <img src="assets/screenshots/models-dark-fa.png" alt="صفحه مدل‌های RySRT" width="100%"> | <img src="assets/screenshots/settings-light-en.png" alt="تنظیمات با پوسته روشن" width="100%"> |

## نصب از Release

آخرین نسخه را برای **ویندوز x64** یا **لینوکس x64** از [صفحه انتشارهای RySRT](https://github.com/Ryan-PG/Ry-SRT/releases/latest) دانلود کنید:

| فایل | روش استفاده |
| --- | --- |
| `RySRT-Setup-<version>-windows-x64.exe` | نصاب کاربر فعلی ویندوز (بدون نیاز به دسترسی ادمین) با میانبر استارت و منوی کلیک راست. |
| `RySRT-<version>-windows-x64-portable.zip` | استخراج کرده و `rysrt.exe` را اجرا کنید (~۲۱ مگابایت). مدل‌ها یک بار در `%LOCALAPPDATA%\RySRT\models` دانلود و بین آپدیت‌ها مشترک می‌مانند. |
| `RySRT-<version>-linux-x64-portable.zip` | استخراج کرده و `./rysrt` را اجرا کنید (در صورت نیاز `chmod +x rysrt`). |
| `SHA256SUMS` | بررسی صحت فایل با `Get-FileHash <file> -Algorithm SHA256` (ویندوز) یا `sha256sum -c SHA256SUMS` (لینوکس). |

> **نکته:** برای استخراج صدا از ویدیو/صوت و ساخت کاور، وجود `ffmpeg` در `PATH` سیستم (یا کنار فایل اجرایی) لازم است.

## خط فرمان (CLI)

</div>

```sh
rysrt "Iceland.mp4"                                   # باز کردن مستقیم فایل در پنجره اصلی
rysrt generate "Iceland.mp4" --language auto --format srt --compact
rysrt translate "Iceland.srt" --target Persian
rysrt status --json
rysrt status --watch --json
rysrt models list --json
rysrt shell install                                   # ثبت منوی کلیک راست ویندوز (حذف با: rysrt shell remove)
```

<div dir="rtl">

مستندات فنی بیشتر: [قرارداد CLI](docs/integrations/rysrt-cli.md) · [ماتریس قابلیت‌ها](docs/redesign/parity.md) · [اندازه‌گیری‌ها](docs/redesign/measurements.md)

## معماری

</div>

```mermaid
flowchart LR
  Media[Video / Audio] --> FFmpeg[FFmpeg 16 kHz PCM]
  FFmpeg --> Core[rysrt-core]
  Mic[Microphone via cpal] --> Core
  Models[TinyASR .tzf + Silero VAD] --> Core
  Core --> SRT[SRT / TXT Builder]
  SRT --> LLM[Chunked LLM Translator via ureq]
  Core --> UI[rysrt-app · Slint UI & CLI]
  Platform[rysrt-platform · Tray, Hotkeys, Shell, Clipboard] --> UI
```

<div dir="rtl">

| مسیر | نقش |
| --- | --- |
| `crates/rysrt-core` | موتور `tinyasr`، کاتالوگ و دانلودر مدل، دیکد و پخش رسانه، ضبط میکروفون (`cpal`)، ساخت SRT، مترجم پارت‌بندی‌شده LLM، صف و تنظیمات. |
| `crates/rysrt-app` | رابط کاربری Slint (`MainWindow`، `CompactCardWindow`، `CompactPillWindow`، `DictationOrbWindow`)، CLI و دو زبانه‌سازی. |
| `crates/rysrt-platform` | منوی کلیک راست ویندوز/لینوکس، Clipboard و Paste، شورتکات سراسری، System Tray و افکت شیشه‌ای پنجره. |
| `packaging/` | نصاب Inno Setup ویندوز (`installer.iss`) و بسته‌بندی لینوکس. |
| `.github/workflows/` | `ci.yml` (بررسی فرمت، تست و بیلد) و `release.yml` (ساخت پرتابل و نصاب). |

## توسعه و ساخت از سورس

پیش‌نیازها: ابزارهای Rust (`rustup`)، وجود `ffmpeg` در `PATH` (و در لینوکس: `libfontconfig1-dev libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev`).

</div>

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --release -p rysrt
```

<div dir="rtl">

برای انتشار نسخه جدید، مقدار `version` را در `Cargo.toml` تنظیم و تگ هم‌نام (`v<version>`) را پوش کنید تا ورکفلوی `release.yml` بیلد و انتشار را انجام دهد.

## مجوزها

[tinyasr و مدل‌های آن تحت GPL-3.0-or-later](https://github.com/dkaraush/tinyasr/blob/main/LICENSE) · [Silero VAD تحت MIT](https://github.com/snakers4/silero-vad) · [Slint](https://slint.dev/) · [cpal](https://github.com/RustAudio/cpal) · [FFmpeg](https://ffmpeg.org/).

</div>
