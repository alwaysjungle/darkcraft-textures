//! Cuts the pieces out of pixel-art sprite sheets for the side-view sprite stamps.
//! `spritecut <out_dir> <sheet_dir>`: every PNG in `sheet_dir` (sorted by name) is sheet N; its
//! flat background (the border's median colour, flooded in from the edges) turns transparent,
//! each piece left standing is written as `out_dir/sNNN_KK.png` with a 64 px thumbnail in
//! `out_dir/thumbs/`, and `out_dir/index.txt` lists `name sheet width height`. Captions and
//! specks (anything under 20 px or 400 px of area) are dropped; a sheet that is one big picture
//! (a level mock-up, a painted backdrop) is kept whole as one backdrop card.

use image::{imageops, Rgba, RgbaImage};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (out, dir) = (std::path::PathBuf::from(&a[0]), &a[1]);
    std::fs::create_dir_all(out.join("thumbs")).unwrap();
    let mut sheets: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))).collect();
    sheets.sort();
    let mut index = String::new();
    let mut total = 0;
    for (si, path) in sheets.iter().enumerate() {
        let Ok(img) = image::open(path) else { continue };
        let mut img = img.to_rgba8();
        let (w, h) = (img.width() as i64, img.height() as i64);
        // background: the median of the border pixels, per channel
        let mut border: Vec<[u8; 3]> = Vec::new();
        for x in 0..w {
            for y in [0, h - 1] {
                let p = img.get_pixel(x as u32, y as u32);
                border.push([p[0], p[1], p[2]]);
            }
        }
        for y in 0..h {
            for x in [0, w - 1] {
                let p = img.get_pixel(x as u32, y as u32);
                border.push([p[0], p[1], p[2]]);
            }
        }
        let bg: [u8; 3] = std::array::from_fn(|c| {
            let mut v: Vec<u8> = border.iter().map(|p| p[c]).collect();
            v.sort_unstable();
            v[v.len() / 2]
        });
        // a vignetted background floods at a looser tolerance; a picture never floods at all
        let mut tol = 14;
        let (back, mut boxes, whole) = loop {
        let near = |p: &Rgba<u8>| (0..3).all(|c| (p[c] as i32 - bg[c] as i32).abs() <= tol);
        // flood the background in from the edges
        let idx = |x: i64, y: i64| (y * w + x) as usize;
        let mut back = vec![false; (w * h) as usize];
        let mut stack: Vec<(i64, i64)> = Vec::new();
        for x in 0..w {
            stack.push((x, 0));
            stack.push((x, h - 1));
        }
        for y in 0..h {
            stack.push((0, y));
            stack.push((w - 1, y));
        }
        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x >= w || y >= h || back[idx(x, y)] || !near(img.get_pixel(x as u32, y as u32)) {
                continue;
            }
            back[idx(x, y)] = true;
            stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        // pieces: 8-connected runs of what is left
        let mut seen = back.clone();
        let mut boxes: Vec<(i64, i64, i64, i64)> = Vec::new();
        for sy in 0..h {
            for sx in 0..w {
                if seen[idx(sx, sy)] {
                    continue;
                }
                let (mut b, mut n) = ((sx, sy, sx, sy), 0usize);
                stack.push((sx, sy));
                seen[idx(sx, sy)] = true;
                while let Some((x, y)) = stack.pop() {
                    n += 1;
                    b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && nx < w && ny < h && !seen[idx(nx, ny)] {
                            seen[idx(nx, ny)] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
                if b.2 - b.0 >= 19 && b.3 - b.1 >= 19 && n >= 400 {
                    boxes.push(b);
                }
            }
        }
        // parts of one piece a few pixels apart (a lamp and its chain) join up
        loop {
            let mut merged = false;
            'o: for i in 0..boxes.len() {
                for j in i + 1..boxes.len() {
                    let (p, q) = (boxes[i], boxes[j]);
                    if p.0 <= q.2 + 3 && q.0 <= p.2 + 3 && p.1 <= q.3 + 3 && q.1 <= p.3 + 3 {
                        boxes[i] = (p.0.min(q.0), p.1.min(q.1), p.2.max(q.2), p.3.max(q.3));
                        boxes.swap_remove(j);
                        merged = true;
                        break 'o;
                    }
                }
            }
            if !merged {
                break;
            }
        }
        let whole = boxes.len() < 2 || boxes.iter().any(|b| ((b.2 - b.0) * (b.3 - b.1)) as f32 > 0.6 * (w * h) as f32);
        if whole && tol < 46 {
            tol += 16;
            continue;
        }
        break (back, boxes, whole);
        };
        if whole {
            boxes = vec![(0, 0, w - 1, h - 1)];
        } else {
            for (i, p) in img.pixels_mut().enumerate() {
                if back[i] {
                    p[3] = 0;
                }
            }
        }
        boxes.sort_by_key(|b| (b.1 / 64, b.0));
        for (k, b) in boxes.iter().enumerate() {
            let (bw, bh) = ((b.2 - b.0 + 1) as u32, (b.3 - b.1 + 1) as u32);
            let piece: RgbaImage = imageops::crop_imm(&img, b.0 as u32, b.1 as u32, bw, bh).to_image();
            let name = format!("s{si:03}_{k:02}");
            piece.save(out.join(format!("{name}.png"))).unwrap();
            // relief for the lit cards: height from the piece's own brightness, as a normal map
            // (OpenGL: +G up) and Bevy's depth map (white = deep)
            let lum = |x: i64, y: i64| -> f32 {
                let p = piece.get_pixel(x.clamp(0, bw as i64 - 1) as u32, y.clamp(0, bh as i64 - 1) as u32);
                if p[3] < 128 { 0.0 } else { (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0 }
            };
            let (mut nm, mut dm) = (image::RgbImage::new(bw, bh), image::GrayImage::new(bw, bh));
            for y in 0..bh as i64 {
                for x in 0..bw as i64 {
                    let (dx, dy) = (lum(x + 1, y) - lum(x - 1, y), lum(x, y + 1) - lum(x, y - 1));
                    let n = [-dx * 2.5, dy * 2.5, 1.0];
                    let l = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
                    let e = |v: f32| ((v / l * 0.5 + 0.5) * 255.0).round() as u8;
                    nm.put_pixel(x as u32, y as u32, image::Rgb([e(n[0]), e(n[1]), e(n[2])]));
                    dm.put_pixel(x as u32, y as u32, image::Luma([((1.0 - lum(x, y)) * 255.0) as u8]));
                }
            }
            nm.save(out.join(format!("{name}_n.png"))).unwrap();
            dm.save(out.join(format!("{name}_d.png"))).unwrap();
            let s = 64.0 / bw.max(bh) as f32;
            let t = imageops::resize(&piece, ((bw as f32 * s) as u32).max(1), ((bh as f32 * s) as u32).max(1), imageops::FilterType::Triangle);
            t.save(out.join("thumbs").join(format!("{name}.png"))).unwrap();
            index += &format!("{name} {si} {bw} {bh}\n");
            total += 1;
        }
    }
    std::fs::write(out.join("index.txt"), index).unwrap();
    println!("{} sheets, {total} pieces", sheets.len());
}
