# Snelgids + Quick guide voor DraveLink 1.1 (reportlab, Helvetica). Draaien: python3 maak_snelgids.py
import os
from reportlab.lib.pagesizes import A4
from reportlab.platypus import SimpleDocTemplate, Paragraph, Spacer, Image, Table, TableStyle
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import cm

HIER = os.path.dirname(os.path.abspath(__file__))
BLAUW = "#2f6db0"
titel = ParagraphStyle("t", fontName="Helvetica-Bold", fontSize=26, leading=30, textColor=BLAUW)
onder = ParagraphStyle("o", fontName="Helvetica", fontSize=12, leading=15, textColor="#5aa6e0")
kop = ParagraphStyle("k", fontName="Helvetica-Bold", fontSize=19, leading=24, textColor=BLAUW, spaceBefore=10, spaceAfter=3, keepWithNext=1)
tekst = ParagraphStyle("b", fontName="Helvetica", fontSize=12.5, leading=17, leftIndent=12)


def gids(taal):
    NL = taal == "nl"
    L = []
    kopblok = Table([[[Paragraph("DraveLink - " + ("snelgids" if NL else "quick guide"), titel),
                       Paragraph(("Chatten en bestanden delen op je eigen netwerk  -  versie 1.1" if NL else
                                  "Chat and share files on your own network  -  version 1.1"), onder)],
                      Image(os.path.join(HIER, "icoon.png"), 2.4 * cm, 2.4 * cm)]], colWidths=[14.2 * cm, 2.8 * cm])
    kopblok.setStyle(TableStyle([("VALIGN", (0, 0), (-1, -1), "MIDDLE"), ("LEFTPADDING", (0, 0), (-1, -1), 0)]))
    L.append(kopblok); L.append(Spacer(1, 6))
    L.append(Image(os.path.join(HIER, "hoofd.png"), 17 * cm, 17 * cm * 922 / 1318))

    def k(t): L.append(Paragraph(t, kop))
    def p(t): L.append(Paragraph(t, tekst))
    def r(a, b): L.append(Paragraph("<b>%s</b>  -  %s" % (a, b), tekst))

    if NL:
        k("Starten")
        p("Dubbelklik DraveLink.exe op een pc. Installeren is niet nodig. Die pc is de 'server' en moet aan blijven.")
        p("Vraagt Windows om toestemming voor het netwerk? Klik op Toestaan.")
        k("Meedoen")
        p("Bovenaan staan de links. Open een link in de browser van je telefoon, tablet of andere pc, en kies een naam.")
        r("Zelfde netwerk", "voor apparaten op hetzelfde wifi als de pc")
        r("Ander netwerk in huis  (nieuw)", "zit er een router achter je modem? Dan maakt DraveLink zelf een doorgang, alleen binnen je eigen huis")
        r("Via Tailscale  (nieuw)", "staat Tailscale aan op pc en telefoon? Dan werkt deze link ook buitenshuis")
        r("Kopieer", "zet die link op het klembord")
        r("Open in browser", "zelf meechatten op deze pc")
        k("Chatten en bestanden")
        p("Klik op Groep voor iedereen, of op een naam voor een privegesprek. Met de paperclip stuur je een bestand.")
        p("In het venster zie je wie er online is, en de groepsberichten. Privegesprekken staan daar niet in.")
        L.append(Spacer(1, 4)); L.append(Image(os.path.join(HIER, "adres.png"), 17 * cm, 17 * cm * 340 / 1318))
        k("Werkt het niet op je telefoon?  (nieuw)")
        p("Klik op de knop 'Werkt het niet op je telefoon?'. Je krijgt stap voor stap uitleg:")
        p("1. Kijk of je telefoon een adres heeft dat met dezelfde drie getallen begint als de pc.")
        p("2. Zo niet, dan zit je telefoon in een ander netwerkje. De knop laat zien of de doorgang via de router gelukt is.")
        p("3. Gastennetwerk? Kies het gewone wifi.")
        k("Goed om te weten")
        p("Alles blijft op je eigen netwerk. Geen cloud, geen account.")
        p("De doorgang via de router gaat alleen open binnen je eigen huis, nooit naar het internet. Sluit je DraveLink af, dan gaat hij weer dicht. Uitzetten kan bij Instellingen.")
        p("Bij Instellingen kun je ook een toegangscode zetten, de poort en de map voor bestanden kiezen.")
        p("Instellingen staan in dravelink_config.json naast het programma (draagbaar).")
        p("Gratis (donationware). Steun: paypal.me/roger076  -  service@dravenlock.nl")
        p("(C) 2026 Dravenlock - Roger &amp; Claudio - GNU GPL v3.0")
        uit = "DraveLink-Snelgids.pdf"
    else:
        k("Getting started")
        p("Double-click DraveLink.exe on one PC. No installation needed. That PC is the 'server' and must stay on.")
        p("Does Windows ask for network permission? Click Allow.")
        k("Joining")
        p("The links are shown at the top. Open one in the browser of your phone, tablet or other PC, and pick a name.")
        r("Same network", "for devices on the same Wi-Fi as the PC")
        r("Other network at home  (new)", "is there a router behind your modem? DraveLink makes a passage itself, only inside your own home")
        r("Via Tailscale  (new)", "is Tailscale on for the PC and the phone? Then this link also works away from home")
        r("Copy", "puts that link on the clipboard")
        r("Open in browser", "chat yourself on this PC")
        k("Chat and files")
        p("Click Group for everyone, or a name for a private chat. Use the paperclip to send a file.")
        p("The window shows who is online and the group messages. Private chats are not shown there.")
        k("Not working on your phone?  (new)")
        p("Click 'Not working on your phone?'. You get step-by-step help:")
        p("1. Check that your phone's address starts with the same three numbers as the PC.")
        p("2. If not, your phone is in a different network. The button shows whether the passage through the router worked.")
        p("3. Guest network? Choose the normal Wi-Fi.")
        k("Good to know")
        p("Everything stays on your own network. No cloud, no account.")
        p("The passage through the router only opens inside your own home, never to the internet. It closes when you quit DraveLink. You can switch it off in Settings.")
        p("In Settings you can also set an access code, the port and the folder for files.")
        p("Settings are stored in dravelink_config.json next to the program (portable).")
        p("Free (donationware). Support: paypal.me/roger076  -  service@dravenlock.nl")
        p("(C) 2026 Dravenlock - Roger &amp; Claudio - GNU GPL v3.0")
        uit = "DraveLink-QuickGuide.pdf"
    SimpleDocTemplate(os.path.join(HIER, uit), pagesize=A4, leftMargin=2 * cm, rightMargin=2 * cm, topMargin=1.4 * cm, bottomMargin=1.4 * cm,
                      title="DraveLink", author="Dravenlock").build(L)
    print("klaar", uit)


gids("nl"); gids("en")
