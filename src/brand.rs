pub const MARK: [[f32; 2]; 12] = [
    [5., 0.],
    [26., 0.],
    [32., 6.],
    [29., 16.],
    [22., 19.],
    [29., 29.],
    [18., 29.],
    [10., 15.],
    [20., 12.],
    [21., 8.],
    [3., 8.],
    [5., 0.],
];
pub const LEG: [[f32; 2]; 4] = [[3., 12.], [10., 12.], [6., 29.], [-1., 29.]];

fn in_shape(x: f32, y: f32, pts: &[[f32; 2]]) -> bool {
    let mut inside = false;
    for ([a, b], [c, d]) in pts.iter().zip(pts.iter().cycle().skip(1)) {
        if (*b > y) != (*d > y) && x < (c - a) * (y - b) / (d - b) + a {
            inside = !inside
        }
    }
    inside
}
pub fn mark(x: f32, y: f32) -> bool {
    in_shape(x, y, &MARK) || in_shape(x, y, &LEG)
}

pub fn pixel(x: f32, y: f32) -> [u8; 4] {
    if mark((x - 9.) / 1.49, (y - 10.) / 1.49) {
        [255, 107, 64, 255]
    } else if ((x - 31.5).abs() - 18.)
        .max(0.)
        .hypot(((y - 31.5).abs() - 18.).max(0.))
        < 13.5
    {
        [23, 23, 25, 255]
    } else {
        [0; 4]
    }
}
