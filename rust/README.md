# AutoClicker Pro 2.0.4 • Windows x64 beta

این نسخه مستقل از پایتون است. در [اجراهای ویندوز](https://github.com/mim-asli/AutoClicker-Pro/actions/workflows/rust-windows.yml?query=branch%3Arust-rewrite) آخرین اجرای موفق شاخهٔ `rust-rewrite` را باز کنید. پس از ورود به گیت‌هاب، از بخش Artifacts یکی از دو فایل زیر را بگیرید و از حالت فشرده خارج کنید.

- برای نصب یا ارتقا، **AutoClicker-Pro-MSI-x64** را انتخاب کنید. از منوی کنار ساعت، نسخهٔ قبلی را با گزینهٔ «خروج» ببندید. سپس فایل MSI را اجرا کنید. نصب برای همهٔ کاربران انجام می‌شود.
- برای اجرای بدون نصب، **AutoClicker-Pro-Windows-x64** را بگیرید و `AutoClickerPro.exe` را اجرا کنید.

![نمای فارسی در حالت تیره](screens/auto.png)

## راهنمای فارسی

- **کلیک خودکار** برای تکرار در مکان فعلی ماوس یا یک نقطهٔ ثابت است. شروع فوری پیش‌فرض این تب است.
- **زمان‌بندی چندنقطه‌ای** فهرست نقاط را یک بار به ترتیب اجرا می‌کند. ساعت شروع را بررسی کنید یا برای اجرای فوری، گزینهٔ «زمان‌بندی شروع» را خاموش کنید. [نمای زمان‌بندی](screens/sequence.png)
- **تنظیمات** برای تغییر میانبر، صدا، رنگ، روشنایی، گزارش CSV و بررسی ساعت است. در این تب میانبر شروع غیرفعال است. [نمای تنظیمات](screens/settings.png)

در تب **تنظیمات**، حالت تایمر برای هر دو تب و «تست بدون کلیک» مشترک است. انتخاب شما تا بستن کامل برنامه حفظ می‌شود.

| حالت | کاربرد |
| --- | --- |
| کم‌مصرف | برای اجراهای طولانی، بدون انتظار فعال |
| متعادل | حالت پیش‌فرض، با حداکثر نیم میلی‌ثانیه انتظار فعال در پایان هر فاصله |
| دقت بالا | با حداکثر سه میلی‌ثانیه انتظار فعال در پایان هر فاصله. در فاصله‌های کوتاه ممکن است یک هستهٔ پردازنده را کامل درگیر کند. |

برای مقایسه روی سیستم خودتان، فاصلهٔ یکسانی وارد کنید و برای هر حالت «تست بدون کلیک» را بزنید. زمان آغاز اجرای برنامه از میانگین تأخیر حذف شده است.

زمان، فاصله، نوع کلیک و مختصات دو تب اول تا وقتی برنامه باز است جداگانه حفظ می‌شوند. قبل از تعویض تب، اجرای جاری را متوقف کنید.


- برای شروع، «تست بدون کلیک» را بزنید. این آزمون دو ثانیه‌ای تنها زمان‌بندی را می‌سنجد. نرخ نمایش‌داده‌شده تعداد کلیک‌های دریافت‌شده توسط برنامهٔ مقصد نیست.
- برای اولین اجرای واقعی، مدت را روی ۱ ثانیه تنظیم کنید و یک پنجرهٔ آزمایشی را هدف بگیرید. در حالت مکان فعلی ابتدا نشانگر را به مقصد ببرید و از F6 استفاده کنید. برای توقف مجدد کلید را بزنید. علامت ! یعنی میانبر ثبت نشده است و باید قبل از شروع، کلید دیگری را انتخاب کنید.
- برای نقطهٔ ثابت در تب اول و برای فهرست نقاط در تب دوم، «انتخاب نقطه» یا «افزودن نقطه» را بزنید، پنجرهٔ برنامه پنهان می‌شود. روی مقصد کلیک چپ کنید یا Space بزنید. راست‌کلیک یا Esc انتخاب را لغو می‌کند. برای هر نقطه دوباره «افزودن نقطه» را بزنید. در حالت توالی می‌توانید چند نقطه اضافه کنید. هر خط شامل دو عدد صحیح با کامای انگلیسی است. مختصات منفی هم پذیرفته می‌شود.
- حالت توالی هر نقطه را یک بار به ترتیب اجرا می‌کند. در دو حالت دیگر، مدت صفر به معنی تکرار تا توقف دستی است. هنگام فعال بودن گزینهٔ تصادفی، فاصله تا ۱۰ میلی‌ثانیه کم یا زیاد می‌شود.
- «بررسی زمان» یک درخواست به ntp.time.ir می‌فرستد. اختلاف معتبر را در برنامه اعمال می‌کند و ساعت ویندوز را تغییر نمی‌دهد. با «بازنشانی» به ساعت سیستم برگردید. برای زمان‌بندی، کلید «زمان‌بندی شروع» را روشن کنید و از ارقام انگلیسی و قالب `09:00:00.123456` استفاده کنید. آفست منفی اجرا را جلو می‌اندازد. اگر زمان گذشته باشد، شمارش معکوس تا روز بعد خواهد بود.
- فعال‌سازی CSV اختیاری است. زمان‌های ثبت‌شده متعلق به فراخوانی ویندوز هستند. برای خروج کامل، روی آیکون کنار ساعت راست‌کلیک کنید و «خروج» را بزنید. بستن پنجره کلیک را متوقف نمی‌کند.

## Build and operate

![Point sequence](screens/sequence.png)

From this directory on Windows x64 with stable Rust MSVC and Visual Studio C++ build tools:

```powershell
cargo test --locked --release
cargo build --locked --release
.\target\release\AutoClickerPro.exe
```

Use **English** to switch language. Auto click repeats at the cursor or a fixed point. Point sequence runs a list once, with scheduling enabled by default. Each tab retains its own inputs for the session. Stop before switching tabs. Settings contains the hotkey, appearance, sound, CSV and NTP controls. Starting clicks is disabled there. Select a mouse button, single or double, and an interval in milliseconds (0.1–3,600,000). For a safe first check run **Timing test**. For actual input, set a short duration and use F6 with the pointer over a harmless target. Fixed and sequence positions use physical desktop pixels. Select **Pick point** or **Add point**. Left-click on the overlay or press Space to save a point. Right-click or Esc cancels. Repeat for each point. The sequence runs once. A double sends two down/up pairs per step.

The app uses a monotonic deadline after Start. Changes to system time, time zone or daylight saving after arming require stopping and rearming. Recheck the countdown before leaving it running. NTP is optional, uses one unauthenticated IPv4 sample over UDP 123, and rejects offsets over 60 seconds. Failed checks clear the correction. Positive manual offsets delay the target and negative values advance it. Microsecond input resolution does not guarantee microsecond delivery.

CSV logs in `%LOCALAPPDATA%\AutoClickerPro` contain one row per dispatched batch, including Unix microseconds around cursor positioning and SendInput, scheduler lateness and completed click pairs. Double-click pairs share one row. Windows accepting a batch does not prove another application processed it. No coordinates or keystrokes are logged. Recording adds overhead and files can grow during long runs. The timing test skips cursor movement, SendInput, jitter and logging.

Closing hides the window. Left-click the notification icon to reopen or right-click for Open, Start / Stop and Exit. Use Exit to stop and flush logs. Settings and NTP correction reset at exit.

## Timer comparison

Run `cargo run --locked --release --example timing` and `python timing.py` from this directory on Windows. They exercise the Rust wait loop and the original Python wait function in the same checkout. Neither sends clicks.

Settings → Timer mode controls both click tabs and the timing test. Eco waits on the OS timer without spinning. Balanced (default) spins for at most the last 500 µs, and Ultra for the last 3 ms. At short intervals Ultra may use an entire logical processor. The timing test excludes the initial startup delay from its mean and maximum.

[Windows x64 measurements](https://github.com/mim-asli/AutoClicker-Pro/actions/runs/51010368568) on a single hosted runner. The order was Rust 2.0.3, Python, Eco, Balanced, Ultra, then the reverse. Each interval used 1000, 200 and 40 samples per run for 1, 10 and 100 ms respectively. Columns show ranges of the two per-run statistics. CPU is process time divided by wall time relative to one logical processor.

| Interval (ms) | Wait implementation | Median late (µs) | P95 late (µs) | CPU (%) |
| ---: | --- | ---: | ---: | ---: |
| 1 | Rust 2.0.3 | 52.9–62.1 | 559.8–581.5 | 0.0 |
| 1 | Python | 0.6 | 1.2 | 98.3–99.8 |
| 1 | Eco | 551.4–553.1 | 567.8–568.2 | 1.0 |
| 1 | Balanced | 48.1–51.3 | 61.9–63.7 | 9.0 |
| 1 | Ultra | 0.0 | 0.1–0.2 | 98.4–99.9 |
| 10 | Rust 2.0.3 | 115.1–119.9 | 601.3–607.0 | 0.8 |
| 10 | Python | 1.1–1.3 | 3.3–3.5 | 26.5–27.3 |
| 10 | Eco | 116.0–117.5 | 615.0–620.9 | 0.0–0.8 |
| 10 | Balanced | 0.0 | 121.8–123.9 | 1.6–2.3 |
| 10 | Ultra | 0.0 | 0.1–0.2 | 25.8–26.6 |
| 100 | Rust 2.0.3 | 186.5–191.0 | 419.5–444.3 | 0.4 |
| 100 | Python | 2.4–3.5 | 5.0 | 1.2–3.1 |
| 100 | Eco | 231.3–384.8 | 524.4–706.5 | 0.0–0.4 |
| 100 | Balanced | 0.1 | 14.0–47.4 | 0.0–0.4 |
| 100 | Ultra | 0.0–0.1 | 0.1 | 0.0–3.1 |

Times are rounded to tenths of a microsecond. Values near zero are limited by clock resolution and measurement overhead. CPU counters are coarse over short runs. The Python measurement includes the call into the wait function. These results describe wait strategies on this runner, not general language performance or end-to-end input latency.
