from pathlib import Path
import resvg_py, io
from PIL import Image
root=Path(__file__).parent
files=['arrow_back','refresh','extension','more_vert']
with (root/'icons.bin').open('wb') as out:
    for side in range(12,65):
        for name in files:
            svg=(root/(name+'.svg')).read_text()
            png=resvg_py.svg_to_bytes(svg_string=svg,width=side,height=side)
            img=Image.open(io.BytesIO(png)).convert('RGBA')
            assert img.size==(side,side)
            out.write(img.getchannel('A').tobytes())
