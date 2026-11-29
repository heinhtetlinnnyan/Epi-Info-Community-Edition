# Fonts bundled with StatCalc

| File | Use | Source | License |
|---|---|---|---|
| Poppins-SemiBold.ttf | screen titles and headings | github.com/google/fonts, `ofl/poppins` | SIL OFL 1.1 (OFL-Poppins.txt) |
| Lato-Regular.ttf | body text, labels, numbers | github.com/google/fonts, `ofl/lato` | SIL OFL 1.1 (OFL-Lato.txt) |
| Lato-Bold.ttf | bold body text | github.com/google/fonts, `ofl/lato` | SIL OFL 1.1 (OFL-Lato.txt) |

Scripts these fonts lack (Myanmar, Thai, CJK, Arabic, ...) are drawn with the
system's own fonts through eframe's `system_fonts` fallback (fontconfig on
Linux), and shaped by harfrust.
