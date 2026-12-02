//! Coordinates, boundary topologies, and neighborhood definitions.

use serde::{Deserialize, Serialize};

/// Von Neumann neighborhood offsets in canonical order: north, east, south, west.
pub const VON_NEUMANN: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// Moore neighborhood offsets in canonical order: N, NE, E, SE, S, SW, W, NW.
pub const MOORE: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// Weight of a diagonal neighbor relative to an axis neighbor.
///
/// Diagonal cells are farther away by a factor of `sqrt(2)`, so their
/// influence on diffusion-like exchange is scaled by `1 / sqrt(2)`.
pub const DIAGONAL_WEIGHT: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Per-neighbor weights matching the canonical [`MOORE`] order:
/// `1.0` for the four axis neighbors, [`DIAGONAL_WEIGHT`] for the four
/// diagonals.
pub const MOORE_WEIGHTS: [f64; 8] = [
    1.0,
    DIAGONAL_WEIGHT,
    1.0,
    DIAGONAL_WEIGHT,
    1.0,
    DIAGONAL_WEIGHT,
    1.0,
    DIAGONAL_WEIGHT,
];

/// Sum of all [`MOORE_WEIGHTS`] (`4 + 4 / sqrt(2) ~ 6.828`).
///
/// Weighted exchange schemes must scale their rate by this sum to stay
/// mass-conserving and positivity-preserving.
pub const MOORE_WEIGHT_SUM: f64 = 4.0 + 4.0 * DIAGONAL_WEIGHT;

/// The four cardinal (Von Neumann) directions in clockwise order from North.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CardinalDirection {
    /// North (`dx = 0, dy = -1`).
    North,
    /// East (`dx = 1, dy = 0`).
    East,
    /// South (`dx = 0, dy = 1`).
    South,
    /// West (`dx = -1, dy = 0`).
    West,
}

impl CardinalDirection {
    /// All four cardinal directions in canonical clockwise order.
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// Converts to the corresponding Moore [`Direction`].
    #[must_use]
    pub const fn as_direction(self) -> Direction {
        match self {
            Self::North => Direction::North,
            Self::East => Direction::East,
            Self::South => Direction::South,
            Self::West => Direction::West,
        }
    }

    /// Coordinate delta `(dx, dy)`.
    #[must_use]
    pub const fn offset(self) -> (i32, i32) {
        self.as_direction().offset()
    }

    /// Opposite cardinal direction.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

/// The eight Moore neighborhood directions in canonical clockwise order from North.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Direction {
    /// North (`0, -1`).
    North,
    /// North-East (`1, -1`).
    NorthEast,
    /// East (`1, 0`).
    East,
    /// South-East (`1, 1`).
    SouthEast,
    /// South (`0, 1`).
    South,
    /// South-West (`-1, 1`).
    SouthWest,
    /// West (`-1, 0`).
    West,
    /// North-West (`-1, -1`).
    NorthWest,
}

impl Direction {
    /// All eight Moore directions in canonical clockwise order.
    pub const ALL: [Self; 8] = [
        Self::North,
        Self::NorthEast,
        Self::East,
        Self::SouthEast,
        Self::South,
        Self::SouthWest,
        Self::West,
        Self::NorthWest,
    ];

    /// Integer coordinate offset `(dx, dy)` where `+x` is east and `+y` is south.
    #[must_use]
    pub const fn offset(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        }
    }

    /// Unit direction vector `(ux, uy)` in geographic `(east, north)` coordinates
    /// (`+east` = `+x`, `+north` = `-y`).
    #[must_use]
    pub const fn unit_east_north(self) -> (f64, f64) {
        match self {
            Self::North => (0.0, 1.0),
            Self::NorthEast => (DIAGONAL_WEIGHT, DIAGONAL_WEIGHT),
            Self::East => (1.0, 0.0),
            Self::SouthEast => (DIAGONAL_WEIGHT, -DIAGONAL_WEIGHT),
            Self::South => (0.0, -1.0),
            Self::SouthWest => (-DIAGONAL_WEIGHT, -DIAGONAL_WEIGHT),
            Self::West => (-1.0, 0.0),
            Self::NorthWest => (-DIAGONAL_WEIGHT, DIAGONAL_WEIGHT),
        }
    }

    /// Distance-adjusted exchange weight (`1.0` for axis, `1 / sqrt(2)` for diagonals).
    #[must_use]
    pub const fn weight(self) -> f64 {
        match self {
            Self::North | Self::East | Self::South | Self::West => 1.0,
            Self::NorthEast | Self::SouthEast | Self::SouthWest | Self::NorthWest => {
                DIAGONAL_WEIGHT
            }
        }
    }

    /// True if this direction is diagonal.
    #[must_use]
    pub const fn is_diagonal(self) -> bool {
        matches!(
            self,
            Self::NorthEast | Self::SouthEast | Self::SouthWest | Self::NorthWest
        )
    }

    /// Opposite direction across a cell face.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::NorthEast => Self::SouthWest,
            Self::East => Self::West,
            Self::SouthEast => Self::NorthWest,
            Self::South => Self::North,
            Self::SouthWest => Self::NorthEast,
            Self::West => Self::East,
            Self::NorthWest => Self::SouthEast,
        }
    }

    /// Returns the matching [`CardinalDirection`] if this is an axis direction.
    #[must_use]
    pub const fn as_cardinal(self) -> Option<CardinalDirection> {
        match self {
            Self::North => Some(CardinalDirection::North),
            Self::East => Some(CardinalDirection::East),
            Self::South => Some(CardinalDirection::South),
            Self::West => Some(CardinalDirection::West),
            Self::NorthEast | Self::SouthEast | Self::SouthWest | Self::NorthWest => None,
        }
    }
}

/// Named references to all eight Moore neighbors of a cell.
#[derive(Debug, Clone, Copy)]
pub struct MooreNeighbors<'a, T> {
    /// North neighbor (`0, -1`).
    pub north: &'a T,
    /// North-East neighbor (`1, -1`).
    pub north_east: &'a T,
    /// East neighbor (`1, 0`).
    pub east: &'a T,
    /// South-East neighbor (`1, 1`).
    pub south_east: &'a T,
    /// South neighbor (`0, 1`).
    pub south: &'a T,
    /// South-West neighbor (`-1, 1`).
    pub south_west: &'a T,
    /// West neighbor (`-1, 0`).
    pub west: &'a T,
    /// North-West neighbor (`-1, -1`).
    pub north_west: &'a T,
}

impl<'a, T> MooreNeighbors<'a, T> {
    /// Constructs [`MooreNeighbors`] by resolving each [`Direction`] with `f`.
    #[must_use]
    pub fn from_fn(mut f: impl FnMut(Direction) -> &'a T) -> Self {
        Self {
            north: f(Direction::North),
            north_east: f(Direction::NorthEast),
            east: f(Direction::East),
            south_east: f(Direction::SouthEast),
            south: f(Direction::South),
            south_west: f(Direction::SouthWest),
            west: f(Direction::West),
            north_west: f(Direction::NorthWest),
        }
    }

    /// Constructs [`MooreNeighbors`] where every slot points to the same `value`.
    #[must_use]
    pub const fn uniform(value: &'a T) -> Self {
        Self {
            north: value,
            north_east: value,
            east: value,
            south_east: value,
            south: value,
            south_west: value,
            west: value,
            north_west: value,
        }
    }

    /// Looks up the neighbor in `direction`.
    #[must_use]
    #[inline]
    pub const fn get(&self, direction: Direction) -> &'a T {
        match direction {
            Direction::North => self.north,
            Direction::NorthEast => self.north_east,
            Direction::East => self.east,
            Direction::SouthEast => self.south_east,
            Direction::South => self.south,
            Direction::SouthWest => self.south_west,
            Direction::West => self.west,
            Direction::NorthWest => self.north_west,
        }
    }

    /// Looks up one of the four cardinal neighbors.
    #[must_use]
    #[inline]
    pub const fn get_cardinal(&self, direction: CardinalDirection) -> &'a T {
        self.get(direction.as_direction())
    }

    /// Iterates `(Direction, &'a T)` in canonical clockwise order without allocation.
    pub fn iter(&self) -> impl Iterator<Item = (Direction, &'a T)> + '_ {
        Direction::ALL.into_iter().map(|dir| (dir, self.get(dir)))
    }

    /// Iterates `(Direction, weight, &'a T)` in canonical clockwise order without allocation.
    pub fn iter_weighted(&self) -> impl Iterator<Item = (Direction, f64, &'a T)> + '_ {
        Direction::ALL
            .into_iter()
            .map(|dir| (dir, dir.weight(), self.get(dir)))
    }

    /// Iterates the four cardinal neighbors `(CardinalDirection, &'a T)`.
    pub fn iter_cardinal(&self) -> impl Iterator<Item = (CardinalDirection, &'a T)> + '_ {
        CardinalDirection::ALL
            .into_iter()
            .map(|dir| (dir, self.get_cardinal(dir)))
    }
}

/// Boundary topology controlling how coordinates beyond grid edges resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Topology {
    /// Box world: out-of-bounds neighbors mirror the boundary cell (no flux across edges).
    #[default]
    Clamped,
    /// Cylindrical planet: east-west (`x`) wraps longitudinally, north-south (`y`) clamps at poles.
    Planetary,
    /// Torus: both `x` and `y` wrap around modulo grid dimensions.
    Toroidal,
}

/// Checks whether an offset coordinate is inside a `width x height` grid.
#[must_use]
pub fn in_bounds(x: i64, y: i64, width: u32, height: u32) -> bool {
    x >= 0 && y >= 0 && x < i64::from(width) && y < i64::from(height)
}

/// Resolves a neighbor coordinate `(x + dx, y + dy)` under the given [`Topology`].
///
/// Always returns an in-bounds coordinate when `width > 0` and `height > 0`.
/// Pairwise neighbor symmetry is preserved across all three topologies,
/// keeping symmetric exchange rules mass-conserving.
#[must_use]
#[inline]
pub fn resolve_neighbor(
    x: usize,
    y: usize,
    dx: i32,
    dy: i32,
    width: usize,
    height: usize,
    topology: Topology,
) -> (usize, usize) {
    let raw_x = x as isize + dx as isize;
    let raw_y = y as isize + dy as isize;
    match topology {
        Topology::Clamped => {
            if raw_x < 0 || raw_x >= width as isize || raw_y < 0 || raw_y >= height as isize {
                (x, y)
            } else {
                (raw_x as usize, raw_y as usize)
            }
        }
        Topology::Planetary => {
            if raw_y < 0 || raw_y >= height as isize {
                (x, y)
            } else {
                (raw_x.rem_euclid(width as isize) as usize, raw_y as usize)
            }
        }
        Topology::Toroidal => (
            raw_x.rem_euclid(width as isize) as usize,
            raw_y.rem_euclid(height as isize) as usize,
        ),
    }
}

/// Resolves a neighbor coordinate one step in `direction` under [`Topology`].
#[must_use]
#[inline]
pub fn resolve_direction(
    x: usize,
    y: usize,
    direction: Direction,
    width: usize,
    height: usize,
    topology: Topology,
) -> (usize, usize) {
    let (dx, dy) = direction.offset();
    resolve_neighbor(x, y, dx, dy, width, height, topology)
}

/// Chunk-first index of an in-bounds coordinate.
///
/// Caller must ensure `x < width`, `y < height`, and `chunk_size > 0`.
#[must_use]
#[inline(always)]
pub const fn index_of(x: usize, y: usize, width: usize, height: usize, chunk_size: usize) -> usize {
    let cx = x / chunk_size;
    let rx = x % chunk_size;
    let cy = y / chunk_size;
    let ry = y % chunk_size;
    let rem_w = width - cx * chunk_size;
    let chunk_w = if rem_w < chunk_size {
        rem_w
    } else {
        chunk_size
    };
    let rem_h = height - cy * chunk_size;
    let chunk_h = if rem_h < chunk_size {
        rem_h
    } else {
        chunk_size
    };
    cy * chunk_size * width + cx * chunk_size * chunk_h + ry * chunk_w + rx
}

/// Linear chunk index of an in-bounds coordinate in row-major chunk order.
///
/// Caller must ensure `x < width` and `chunk_size > 0`.
#[must_use]
#[inline(always)]
pub const fn chunk_index_of(x: usize, y: usize, width: usize, chunk_size: usize) -> usize {
    let chunks_x = width.div_ceil(chunk_size);
    (y / chunk_size) * chunks_x + (x / chunk_size)
}

/// Converts cell `(x, y)` center into geographic `(latitude_rad, longitude_rad)`.
///
/// `y = 0` is the northern edge (`+pi/2`), `y = height - 1` is the southern edge (`-pi/2`).
/// `x` spans `[0, 2*pi)` eastward.
#[must_use]
pub fn lat_lon_rad(x: u32, y: u32, width: u32, height: u32) -> (f64, f64) {
    let lat = if height == 0 {
        0.0
    } else {
        (0.5 - (f64::from(y) + 0.5) / f64::from(height)) * std::f64::consts::PI
    };
    let lon = if width == 0 {
        0.0
    } else {
        (f64::from(x) / f64::from(width)) * std::f64::consts::TAU
    };
    (lat, lon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_check() {
        assert!(in_bounds(0, 0, 3, 3));
        assert!(in_bounds(2, 2, 3, 3));
        assert!(!in_bounds(3, 0, 3, 3));
        assert!(!in_bounds(-1, 0, 3, 3));
        assert!(!in_bounds(0, -1, 3, 3));
    }

    #[test]
    fn direction_enum_matches_canonical_order_and_weights() {
        for (i, dir) in Direction::ALL.iter().enumerate() {
            assert_eq!(dir.offset(), MOORE[i]);
            assert_eq!(dir.weight(), MOORE_WEIGHTS[i]);
            assert_eq!(dir.opposite().opposite(), *dir);
        }
        let weight_sum: f64 = Direction::ALL.iter().map(|d| d.weight()).sum();
        assert!((weight_sum - MOORE_WEIGHT_SUM).abs() < 1e-12);
    }

    #[test]
    fn moore_neighbors_iter_weighted_covers_all_eight() {
        let vals = [0, 1, 2, 3, 4, 5, 6, 7];
        let neighbors = MooreNeighbors {
            north: &vals[0],
            north_east: &vals[1],
            east: &vals[2],
            south_east: &vals[3],
            south: &vals[4],
            south_west: &vals[5],
            west: &vals[6],
            north_west: &vals[7],
        };
        let collected: Vec<(Direction, f64, i32)> = neighbors
            .iter_weighted()
            .map(|(d, w, v)| (d, w, *v))
            .collect();
        assert_eq!(collected.len(), 8);
        assert_eq!(collected[0], (Direction::North, 1.0, 0));
        assert_eq!(collected[1], (Direction::NorthEast, DIAGONAL_WEIGHT, 1));
        assert_eq!(collected[7], (Direction::NorthWest, DIAGONAL_WEIGHT, 7));
    }

    #[test]
    fn chunk_first_index_is_bijective_on_unaligned_grid() {
        let width = 65;
        let height = 67;
        let chunk_size = 64;
        let mut seen = vec![false; width * height];
        for y in 0..height {
            for x in 0..width {
                let idx = index_of(x, y, width, height, chunk_size);
                assert!(!seen[idx], "collision at ({x}, {y}) -> {idx}");
                seen[idx] = true;
            }
        }
        assert!(seen.into_iter().all(|s| s));
    }

    #[test]
    fn planetary_topology_wraps_east_west_and_clamps_poles() {
        assert_eq!(
            resolve_neighbor(0, 0, -1, 0, 10, 5, Topology::Planetary),
            (9, 0)
        );
        assert_eq!(
            resolve_neighbor(9, 0, 1, 0, 10, 5, Topology::Planetary),
            (0, 0)
        );
        assert_eq!(
            resolve_neighbor(3, 0, 0, -1, 10, 5, Topology::Planetary),
            (3, 0)
        );
        assert_eq!(
            resolve_neighbor(3, 4, 0, 1, 10, 5, Topology::Planetary),
            (3, 4)
        );
    }

    #[test]
    fn toroidal_topology_wraps_both_axes() {
        assert_eq!(
            resolve_neighbor(0, 0, -1, -1, 10, 5, Topology::Toroidal),
            (9, 4)
        );
        assert_eq!(
            resolve_neighbor(9, 4, 1, 1, 10, 5, Topology::Toroidal),
            (0, 0)
        );
    }

    #[test]
    fn lat_lon_spans_poles_and_equator() {
        let (north, _) = lat_lon_rad(0, 0, 8, 9);
        let (eq, _) = lat_lon_rad(0, 4, 8, 9);
        let (south, _) = lat_lon_rad(0, 8, 8, 9);
        assert!(north > 1.0);
        assert!(eq.abs() < 1e-12);
        assert!(south < -1.0);
    }
}
