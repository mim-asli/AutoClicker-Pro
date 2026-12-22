# Click Test • Windows x64

برنامهٔ مستقل برای سنجش کلیک دستی و بررسی تعداد پیام‌های ماوس که به پنجره می‌رسند. برای اجرا به نصب AutoClicker Pro نیازی نیست.

۱. از بخش Artifacts در [آخرین اجرای موفق ویندوز](https://github.com/mim-asli/AutoClicker-Pro/actions/workflows/rust-windows.yml?query=branch%3Arust-rewrite) فایل **ClickTest-Windows-x64** را دانلود کنید و از حالت فشرده خارج کنید.

۲. برنامه را باز کنید. مدت آزمون را روی ۱، ۵، ۱۰ یا ۳۰ ثانیه بگذارید. با اولین فشار دکمهٔ چپ، راست یا وسط ماوس در کادر سبز، آزمون آغاز می‌شود. برای تست خودکار، نشانگر را روی کادر ببرید و میانبر AutoClicker را بزنید.

۳. برای مقایسهٔ ساده، کلیک چپ تکی، فاصلهٔ ۱۰ میلی‌ثانیه، مدت ۱۰ ثانیه و فاصلهٔ تصادفی خاموش را انتخاب کنید. مقدار اسمی حدود ۱۰۰۰ کلیک است. آزمون با اولین کلیک دریافتی شروع می‌شود و ساعت توقف دو برنامه لزوماً یکسان نیست.

۴. پس از توقف اتوکلیکر، با «ذخیره CSV» نتیجه را در پوشهٔ `%LOCALAPPDATA%\ClickTest` ذخیره کنید. با انتخاب زمان جدید یا بازنشانی، نتیجه از حافظه پاک می‌شود.

![نتیجهٔ آزمون ۲۵ کلیک روی ویندوز](screens/click-test.png)

## Measurement

Click Test uses the Windows message handler's monotonic timestamps. It counts button-down events inside the target from the first press until the selected duration expires, excluding the end instant. A double-click generates two presses. CPS equals the count divided by elapsed seconds. The mean interval uses the first and last arrivals and the number of gaps. The histogram divides the full trial into 64 equal time bins. CSV includes the Unix timestamp, elapsed time and gap in microseconds, button and window-relative coordinates.

Queueing and scheduling can change arrival times. The receiver cannot infer the exact injection time or measure another app's response. Do not minimize or cover the target during the trial.

Build from the rust directory with `cargo build --release --locked --bin ClickTest`.
