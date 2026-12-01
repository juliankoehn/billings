"""Erzeugt die Briefpapier-Testdateien (einmalig ausführen, Ergebnis ist eingecheckt)."""
from PIL import Image, ImageDraw


def raw_pdf(content: bytes) -> bytes:
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R "
        b"/Resources << /Font << /F1 5 0 R >> >> >>",
        b"<< /Length %d >>\nstream\n" % len(content) + content + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    out = bytearray(b"%PDF-1.7\n")
    offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for off in offsets:
        out += b"%010d 00000 n \n" % off
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)
    return bytes(out)


# Briefpapier: Farbbalken oben, Linie unten, Text in der Fußzone
content = (
    b"0.06 0.46 0.43 rg 0 790 595 52 re f\n"
    b"0.1 0.1 0.1 RG 0.5 w 70 60 m 540 60 l S\n"
    b"BT /F1 8 Tf 0.3 0.3 0.3 rg 70 45 Td (Muster GmbH - Briefpapier) Tj ET\n"
)
open("letterhead.pdf", "wb").write(raw_pdf(content))
open("broken.pdf", "wb").write(b"%PDF-1.7\nthis is not a pdf at all\n")

im = Image.new("RGB", (1240, 1754), "white")  # A4 bei 150 dpi
d = ImageDraw.Draw(im)
d.rectangle([0, 0, 1240, 110], fill=(190, 18, 60))
im.save("letterhead-rgb.jpg", quality=85)
im.convert("CMYK").save("letterhead-cmyk.jpg", quality=85)
