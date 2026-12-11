"""The main menu's title portal: Austin's splash portal (assets/launcher/splash.png), shrunk
and turned, as a strip of frames (content/sprites/ui/title-portal.png) the client cycles
behind the game's name. Run from LotL/: python3 tools/make_title_portal.py"""
from PIL import Image

N, SIZE = 36, 120
src = Image.open("assets/launcher/splash.png").convert("RGBA").resize((SIZE, SIZE), Image.LANCZOS)
strip = Image.new("RGBA", (SIZE * N, SIZE))
for k in range(N):
    # Turned the way it swirls (the launcher spins it the same way).
    strip.paste(src.rotate(360 * k / N, Image.BICUBIC), (k * SIZE, 0))
strip.save("content/sprites/ui/title-portal.png")
