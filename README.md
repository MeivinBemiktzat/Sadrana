# סדרנא

מנהלת קבצים, ידע ואוטומציות ל-Windows, ‏macOS, ‏Linux ואנדרואיד, בשיחה בעברית. הקבצים והאינדקס נשארים במכשיר. לבקשות שדורשות AI משמש Gemini, במפתח API של המשתמש, או מודל שרץ במחשב עצמו.

## התקנה

הקבצים נמצאים ב[דף המהדורות](https://github.com/MeivinBemiktzat/Sadrana/releases/latest).

| מערכת | קובץ | נתונים | מפתח ה-API מוצפן באמצעות |
|---|---|---|---|
| Windows 10 ו-11, ‏64 סיביות | `Sadrana-Setup-<גרסה>.exe` | `%LOCALAPPDATA%\Sadrana` | DPAPI |
| macOS 11 ומעלה | `Sadrana-<גרסה>.dmg` | `~/Library/Application Support/Sadrana` | Keychain |
| Linux x86_64 עם WebKitGTK 4.1 | ‏deb, ‏rpm או AppImage | `~/.local/share/Sadrana` | מאגר הסודות של שולחן העבודה, ובהיעדרו קובץ שרק המשתמש קורא |
| Android 7 ומעלה | `Sadrana-<גרסה>.apk` | האחסון הפנימי של האפליקציה | Android Keystore |

קובצי ההתקנה אינם חתומים בתעודה מסחרית. ב-Windows עשויה להופיע אזהרת SmartScreen, וב-macOS מאשרים בפעם הראשונה בהגדרות המערכת, פרטיות ואבטחה.

## מודל מקומי

בהגדרות, בינה מלאכותית, בוחרים קובץ gguf. המודל רץ באמצעות `llama-server` של [Spark Edge](https://github.com/menachem-dadon/Spark-Edge), בגרסה שנעולה ב-`scripts/engine.sh`, ומאזין רק בתוך המכשיר ועם מפתח חד-פעמי. רכיב הזרמת המומחים מהדיסק מופץ ברישיון PolyForm Noncommercial 1.0.0 ולכן מותר לשימוש לא מסחרי בלבד. שאר המנוע ברישיון MIT.

## מבנה הקוד

| תיקייה | תוכן |
|---|---|
| `core` | הליבה: סריקה, חיפוש, כפילויות, פרויקטים, גרף, אוטומציות, כלים, Gemini, אישור ושחזור |
| `app` | המעטפת למחשב: `shell.rs` משותף, ולכל מערכת `windows.rs`, ‏`mac.rs` ו-`linux.rs` |
| `mobile`, `android` | הגשר והאפליקציה לאנדרואיד |
| `ui` | הממשק (Preact) |
| `installer`, `scripts` | המתקין והבנייה |
| `devserver` | הרצת הממשק והליבה בדפדפן, לפיתוח בלבד |

כל שינוי בקבצים עובר דרך `core/src/ops.rs`: הצעה, אישור, ביצוע ורישום שמאפשר ביטול. הוספת פעולה לאוטומציות ולכלים נעשית ב-`core/src/flow.rs` וב-`ui/src/steps.jsx`.

טקסט חדש בממשק נכתב בעברית, והתרגום שלו מתווסף ל-`ui/src/en.json`. אותו מילון משמש גם את התראות Windows.

## בנייה ובדיקות

```bash
scripts/build.sh              # Windows, נבנה ב-Linux
scripts/linux.sh              # deb, rpm, AppImage
scripts/mac.sh                # dmg, ב-macOS בלבד
scripts/android.sh            # apk
cargo test -p sadrana-core
```

ה-workflow ‏`release` בונה לכל המערכות, מפעיל כל אחת מהן ומפרסם מהדורה כשהגרסה ב-`Cargo.toml` עולה. ה-APK נחתם בסודות `ANDROID_KEYSTORE` ו-`ANDROID_KEYSTORE_PASSWORD` של המאגר; בלעדיהם המהדורה אינה מתפרסמת.

ה-workflow ‏`windows` בונה את המתקין, מתקין אותו ב-Windows, מפעיל את הממשק מקצה לקצה, משדרג ומסיר.

הודעות הרישיון של רכיבי צד שלישי נכללות בהתקנה, בקובץ `licenses.txt`.
