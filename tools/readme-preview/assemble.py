"""Turns the PNG frames from `readme-preview` into docs/demo.gif.

    cargo run --manifest-path tools/readme-preview/Cargo.toml -- /tmp/preview
    python3 tools/readme-preview/assemble.py /tmp/preview/frames docs/demo.gif
"""
import glob
import sys

from PIL import Image

frames = [Image.open(f).convert("RGB") for f in sorted(glob.glob(sys.argv[1] + "/f*.png"))]
palette = frames[0].quantize(colors=96, method=Image.Quantize.MEDIANCUT)
quantized = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
quantized[0].save(sys.argv[2], save_all=True, append_images=quantized[1:], duration=66, loop=0, optimize=True, disposal=1)
