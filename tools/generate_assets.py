import os
import math
from PIL import Image, ImageDraw, ImageFilter

def ensure_dir(path):
    os.makedirs(os.path.dirname(path), exist_ok=True)

def generate_star_png(path, size=256):
    ensure_dir(path)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    center = size / 2.0
    radius = size / 2.0
    
    # We will compute pixel by pixel RGBA
    pixels = img.load()
    for y in range(size):
        for x in range(size):
            nx = (x - center) / radius
            ny = (y - center) / radius
            r = math.sqrt(nx * nx + ny * ny)
            if r >= 1.0:
                continue
            
            # 4-pointed star rays (45-degree rotated)
            u = (nx + ny) * 0.7071
            v = (nx - ny) * 0.7071
            
            ray_u = math.exp(-((u / 0.85)**2 + (v / 0.08)**2))
            ray_v = math.exp(-((v / 0.85)**2 + (u / 0.08)**2))
            ray = max(ray_u, ray_v)
            
            core = math.exp(-(nx*nx + ny*ny) / (2.0 * (0.15**2)))
            glow = math.exp(-(nx*nx + ny*ny) / (2.0 * (0.45**2))) * 0.4
            
            alpha = max(0.0, min(1.0, ray * 0.85 + core * 0.95 + glow))
            if alpha > 0.005:
                v_val = int(255 * max(0.0, min(1.0, 0.6 + core * 0.4)))
                pixels[x, y] = (v_val, v_val, v_val, int(alpha * 255))
                
    img.save(path)
    print(f"Generated {path}")

def generate_diamond_png(path, size=256):
    ensure_dir(path)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    center = size / 2.0
    radius = size / 2.0
    pixels = img.load()
    
    for y in range(size):
        for x in range(size):
            nx = (x - center) / radius
            ny = (y - center) / radius
            
            u = (nx + ny) * 0.7071
            v = (nx - ny) * 0.7071
            
            ray_u = math.exp(-((u / 0.95)**2 + (v / 0.04)**2))
            ray_v = math.exp(-((v / 0.95)**2 + (u / 0.04)**2))
            ray = max(ray_u, ray_v)
            
            diamond = max(0.0, 1.0 - (abs(nx) + abs(ny)) / 0.35)
            diamond = diamond * diamond * (3.0 - 2.0 * diamond)
            core = math.exp(-(nx*nx + ny*ny) / (2.0 * (0.08**2)))
            
            alpha = max(0.0, min(1.0, ray * 0.9 + diamond * 0.85 + core * 0.9))
            if alpha > 0.005:
                v_val = int(255 * max(0.0, min(1.0, 0.7 + core * 0.3)))
                pixels[x, y] = (v_val, v_val, v_val, int(alpha * 255))
                
    img.save(path)
    print(f"Generated {path}")

def generate_crescent_png(path, size=256):
    ensure_dir(path)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    center = size / 2.0
    radius = size / 2.0
    pixels = img.load()
    
    for y in range(size):
        for x in range(size):
            nx = (x - center) / radius
            ny = (y - center) / radius
            r = math.sqrt(nx * nx + ny * ny)
            theta = math.atan2(ny, nx)
            
            ang_t = max(0.0, min(1.0, (theta + 0.9) / 1.7))
            ang = ang_t * ang_t * (3.0 - 2.0 * ang_t)
            ang_win = max(0.0, ang * (1.0 - ang)) * 4.0
            
            band_t = max(0.0, min(1.0, (r - 0.4) / 0.5))
            band = band_t * (1.0 - band_t) * 4.0
            
            alpha = max(0.0, min(1.0, ang_win * band * (1.15 - r * 0.5)))
            if alpha > 0.01:
                v_val = int(255 * max(0.0, min(1.0, 0.6 + band_t * 0.4)))
                pixels[x, y] = (v_val, v_val, v_val, int(alpha * 255))
                
    img.save(path)
    print(f"Generated {path}")

def generate_reticle_png(path, size=256):
    ensure_dir(path)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    center = size / 2.0
    
    # Outer ring
    r_outer = size * 0.35
    r_inner = size * 0.31
    draw.ellipse([center - r_outer, center - r_outer, center + r_outer, center + r_outer], outline=(255, 255, 255, 220), width=3)
    
    # Inner dot
    r_dot = 3
    draw.ellipse([center - r_dot, center - r_dot, center + r_dot, center + r_dot], fill=(255, 255, 255, 240))
    
    # 4 tick marks (Top, Bottom, Left, Right)
    t_len = 16
    t_gap = size * 0.38
    # Top
    draw.line([(center, center - t_gap), (center, center - t_gap - t_len)], fill=(255, 255, 255, 230), width=3)
    # Bottom
    draw.line([(center, center + t_gap), (center, center + t_gap + t_len)], fill=(255, 255, 255, 230), width=3)
    # Left
    draw.line([(center - t_gap, center), (center - t_gap - t_len, center)], fill=(255, 255, 255, 230), width=3)
    # Right
    draw.line([(center + t_gap, center), (center + t_gap + t_len, center)], fill=(255, 255, 255, 230), width=3)
    
    img.save(path)
    print(f"Generated {path}")

def generate_hit_marker_png(path, size=256):
    ensure_dir(path)
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    center = size / 2.0
    
    gap = 12
    length = 28
    width = 4
    
    # 4 diagonal ticks
    offsets = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
    for dx, dy in offsets:
        x1 = center + dx * gap
        y1 = center + dy * gap
        x2 = center + dx * (gap + length)
        y2 = center + dy * (gap + length)
        draw.line([(x1, y1), (x2, y2)], fill=(255, 255, 255, 255), width=width)
        
    img.save(path)
    print(f"Generated {path}")

if __name__ == "__main__":
    generate_star_png("assets/fx/star.png")
    generate_diamond_png("assets/fx/diamond.png")
    generate_crescent_png("assets/fx/crescent.png")
    generate_reticle_png("assets/ui/hud/reticle.png")
    generate_hit_marker_png("assets/ui/hud/hit_marker.png")
