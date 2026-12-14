#!/usr/bin/env python3
"""Create placeholder BMP files for WiX installer."""
import struct
import os

def create_bmp(path: str, width: int, height: int, color_fn):
    """Create a BMP file with given dimensions and color function."""
    file_size = 14 + 40 + width * height * 4
    with open(path, 'wb') as f:
        # BMP Header
        f.write(b'BM')
        f.write(struct.pack('<I', file_size))
        f.write(struct.pack('<I', 0))
        f.write(struct.pack('<I', 54))
        # DIB Header
        f.write(struct.pack('<I', 40))
        f.write(struct.pack('<i', width))
        f.write(struct.pack('<i', -height))  # top-down
        f.write(struct.pack('<H', 1))
        f.write(struct.pack('<H', 32))
        f.write(struct.pack('<I', 0))
        f.write(struct.pack('<I', width * height * 4))
        f.write(struct.pack('<i', 0))
        f.write(struct.pack('<i', 0))
        f.write(struct.pack('<I', 0))
        f.write(struct.pack('<I', 0))
        # Pixel data
        for y in range(height):
            for x in range(width):
                r, g, b = color_fn(x, y, width, height)
                f.write(bytes([b, g, r, 255]))  # BGRA

# Banner: 493x58 (WiX requirement)
create_bmp('assets/banner.bmp', 493, 58, 
           lambda x, y, w, h: (50, int(100 * y / h), int(255 * x / w)))

# Dialog: 493x312 (WiX requirement)
create_bmp('assets/dialog.bmp', 493, 312,
           lambda x, y, w, h: (30, 30, 60))

print("Created banner.bmp and dialog.bmp")

# Create a simple .ico file (actually just a 32x32 BMP renamed)
# For a real .ico, use a proper tool. This is a placeholder.
create_bmp('assets/icon.bmp', 32, 32,
           lambda x, y, w, h: (100, 50, 200))
os.rename('assets/icon.bmp', 'assets/icon.ico')
print("Created icon.ico (placeholder - replace with real .ico)")
