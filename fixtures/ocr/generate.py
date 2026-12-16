"""Regenerate synthetic test inputs. Never takes screenshots or sends mail."""

from email.message import EmailMessage
from email.policy import SMTP
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont
from reportlab.pdfgen import canvas

HERE = Path(__file__).resolve().parent
TERMINALS = {
    "terminal-light": ["$ git statsu", "git: 'statsu' is not a git command. See 'git --help'."],
    "terminal-dark": ["$ git brnach", "git: 'brnach' is not a git command.", "See 'git --help'."],
}
EMAILS = {
    "email": ["Hi Lee,", "Could we meet on Tuesday at 3 PM?", "Thanks,", "Alex"],
    "email-alt": ["Hello Sam,", "Can you share the project update by Friday?", "Regards,", "Jo"],
}
TABLES = {
    "table": ([40, 230, 510], [
        ["Code", "Date", "Amount"],
        ["0042", "2026-02-24", "19.50"],
        ["0038", "", "-12.75"],
        ["0157", "2026-03-14", "128.40"],
    ]),
    "table-alt": ([36, 318, 478], [
        ["Date", "Code", "Price"],
        ["2026-08-27", "0025", "42.15"],
        ["2026-09-12", "0098", ""],
        ["2026-09-25", "0022", "-16.20"],
    ]),
}


def raster(stem, labels, width, height, mono=False, dark=False):
    for scale in [1, 2]:
        fg, bg = ("#f2f4f8", "#1b2026") if dark else ("#11181e", "#fcfcfc")
        image = Image.new("RGB", (width * scale, height * scale), bg)
        draw = ImageDraw.Draw(image)
        font = ImageFont.truetype("DejaVuSansMono.ttf" if mono else "DejaVuSans.ttf", 24 * scale)
        for x, y, text in labels:
            draw.text((x * scale, y * scale), text, fill=fg, font=font, anchor="ls")
        suffix = "" if scale == 1 else "-2x"
        image.save(HERE / f"{stem}{suffix}.png", dpi=(96 * scale,) * 2)


for name, lines in TERMINALS.items():
    (HERE / f"{name}.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    raster(name, [(30, 52 + 40 * i, line) for i, line in enumerate(lines)], 850, 176,
           mono=True, dark=name.endswith("-dark"))

for name, lines in EMAILS.items():
    mail = EmailMessage(policy=SMTP)
    mail["From"] = f"{lines[-1]} <sender@example.invalid>"
    mail["To"] = "reader@example.invalid"
    mail["Subject"] = "Scheduling" if name == "email" else "Project notes"
    mail["Date"] = "Mon, 05 Oct 2026 10:00:00 +0000"
    mail.set_content("\n".join(lines))
    (HERE / f"{name}.eml").write_bytes(mail.as_bytes())
    raster(name, [(30, 50 + 43 * i, line) for i, line in enumerate(lines)], 666, 222)

for name, (xs, rows) in TABLES.items():
    (HERE / f"{name}.tsv").write_text("".join("\t".join(row) + "\n" for row in rows), encoding="utf-8")
    labels = [(x, 56 + i * 56, cell) for i, row in enumerate(rows)
              for x, cell in zip(xs, row) if cell]
    raster(name, labels, 680, 275)
    # Same baseline anchors as the PNG, standard PDF fonts, no local file references.
    pdf = canvas.Canvas(str(HERE / f"{name}.pdf"), pagesize=(680, 275),
                        pageCompression=1, invariant=1)
    pdf.setTitle("Seam | Synthetic " + name)
    pdf.setAuthor("Seam")
    pdf.setFont("Helvetica", 24)
    for x, y, cell in labels:
        pdf.drawString(x, 275 - y, cell)
    pdf.showPage()
    pdf.save()
