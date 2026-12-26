"""Canopy's little sprout, drawn at native resolution for each platform."""
from PIL import Image, ImageDraw
from pathlib import Path


def icon():
    im = Image.new("RGBA",(1024,1024))
    draw = ImageDraw.Draw(im)
    draw.rounded_rectangle((32,32,992,992),224,"#103c35")
    draw.pieslice((158,210,866,918),180,360,"#bdf6ad")
    draw.pieslice((158,210,866,918),180,236,"#78dbae")
    draw.rounded_rectangle((466,510,558,825),45,"#bdf6ad")
    for x in (403,621):
        draw.rounded_rectangle((x-27,380,x+27,466),26,"#103c35")
    draw.arc((457,406,567,506),10,170,"#103c35",22)
    return im


if __name__ == "__main__":
    target = Path("assets")
    target.mkdir(exist_ok=True)
    im = icon()
    im.resize((256,256),Image.Resampling.LANCZOS).save(target/"canopy.png")
    for ext in ("ico","icns"):
        im.save(target/("canopy."+ext))
