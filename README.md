# DraveLink

Chatten en bestanden delen op je eigen netwerk - zonder internet, zonder cloud. Onderdeel van de Dravenlock-reeks.

![DraveLink](snelgids/hoofd.png)

*Categorie: Tools en kantoor · versie 1.1 · nu in Rust: 3,6 MB in plaats van 37 MB*

## ⬇️ Downloaden (Windows, niets installeren)

### [👉 Download DraveLink 1.1](https://github.com/mbrv4ever/DraveLink/releases/latest)

1. Download het **.zip**-bestand en pak het uit (rechtsklik → **Alles uitpakken...**).
2. Dubbelklik op **DraveLink.exe**. Vraagt Windows om netwerktoestemming? Klik op **Toestaan**.
3. Open een van de links bovenin op je telefoon, tablet of andere pc, en kies een naam.

> Zie je een blauw scherm "Windows heeft uw pc beschermd"? Klik op **Meer informatie** → **Toch uitvoeren**.

## Wat kan het?

- Groepschat en privégesprekken, en bestanden delen, gewoon via de browser.
- **Zelfde netwerk:** werkt meteen voor apparaten op hetzelfde wifi.
- **Ander netwerk in huis (nieuw in 1.1):** zit er een router achter je modem? Dan vraagt DraveLink die router om een doorgang (UPnP). Dat gebeurt **alleen** als die router zelf achter een modem in huis zit, dus nooit naar het internet. Bij afsluiten gaat de doorgang weer dicht. Uitzetten kan bij Instellingen.
- **Via Tailscale (nieuw in 1.1):** staat Tailscale aan op pc en telefoon, dan zie je ook die link, ook buitenshuis te gebruiken.
- Knop **"Werkt het niet op je telefoon?"** met uitleg stap voor stap.
- Optionele toegangscode. Instellingen in `dravelink_config.json` naast het programma (draagbaar).

Snelgids: [Nederlands](DraveLink-Snelgids.pdf) · [English](DraveLink-QuickGuide.pdf)

## Vanaf de broncode

Rust (stable). Bouwen voor Windows: `cargo build --release --target x86_64-pc-windows-gnu`. Zelftest: `DraveLink.exe --zelftest` (schrijft `cache\zelftest.txt`).

De oude Python-versie (0.6.1) staat nog in de [releases](https://github.com/mbrv4ever/DraveLink/releases/tag/v0.6.1).

## Licentie

Vrije software onder de **GNU GPL v3.0** (zie [LICENSE](LICENSE)). Gemaakt door **Dravenlock** (Roger & Claudio). Donaties welkom, nooit verplicht: [paypal.me/roger076](https://paypal.me/roger076).
