"""The main menu's title portal: Austin's splash portal (assets/launcher/splash.png), shrunk
to one 120 px picture (content/sprites/ui/title-portal.png). The client turns it smoothly
behind the game's name (`Canvas::blit_turned`). Run from LotL/: python3 tools/make_title_portal.py"""
from PIL import Image

SIZE = 120
Image.open("assets/launcher/splash.png").convert("RGBA").resize((SIZE, SIZE), Image.LANCZOS).save("content/sprites/ui/title-portal.png")
