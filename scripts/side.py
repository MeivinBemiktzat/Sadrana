# תמונת הצד של המתקין, מהלוגו הקיים.
import os, sys
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__))
im = Image.new("RGB", (328, 628), "#e8efed")
logo = Image.open(os.path.join(here, "../ui/logo.png")).convert("RGBA")
im.paste(logo, ((328 - logo.width) // 2, 190), logo)
im.save(sys.argv[1])
