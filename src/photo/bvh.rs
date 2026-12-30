//! Four-way binned surface-area hierarchy shared by the district instance
//! list and the triangle lists. No platform-specific code or unsafe loads.
use bevy::math::{Vec3, Vec4};
use std::ops::Range;

const BINS: usize = 12;
const LEAF: usize = 5;
const MASK: u32 = 0x0fff_ffff;

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub lo: Vec3,
    pub hi: Vec3,
}
impl Default for Bounds {
    fn default() -> Self {
        Self {
            lo: Vec3::splat(f32::INFINITY),
            hi: Vec3::splat(f32::NEG_INFINITY),
        }
    }
}
impl Bounds {
    #[inline]
    pub fn include(&mut self, other: Self) {
        self.lo = self.lo.min(other.lo);
        self.hi = self.hi.max(other.hi);
    }
    #[inline]
    pub fn extend(&mut self, v: Vec3) {
        self.lo = self.lo.min(v);
        self.hi = self.hi.max(v);
    }
    fn area(self) -> f32 {
        let d = (self.hi - self.lo).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
    pub fn padded(mut self) -> Self {
        let epsilon = Vec3::splat(0.0001);
        self.lo -= epsilon;
        self.hi += epsilon;
        self
    }
}

/// Direction is intentionally unnormalized in instance space. Hit distances
/// are then directly comparable across all nonuniformly scaled meshes.
#[derive(Clone, Copy)]
pub(super) struct Ray {
    pub o: Vec3,
    pub d: Vec3,
    pub min: f32,
}
impl Ray {
    #[inline]
    pub fn new(o: Vec3, d: Vec3) -> Self {
        Self { o, d, min: 0.00017 }
    }
}

#[derive(Clone, Copy)]
struct Slabs {
    origin: [Vec4; 3],
    inverse: [Vec4; 3],
    minimum: Vec4,
}
impl Slabs {
    #[inline]
    fn from(r: Ray) -> Self {
        Self {
            origin: r.o.to_array().map(Vec4::splat),
            // Avoid 0 * infinity when a parallel ray starts exactly on a face.
            inverse: r.d.to_array().map(|v| {
                Vec4::splat(
                    1. / if v.abs() < 1e-25 {
                        1e-25_f32.copysign(v)
                    } else {
                        v
                    },
                )
            }),
            minimum: Vec4::splat(r.min),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Node {
    planes: [[Vec4; 2]; 3],
    link: [u32; 4],
}
impl Node {
    fn put(&mut self, i: usize, b: Bounds, id: u32) {
        for k in 0..3 {
            self.planes[k][0][i] = b.lo[k];
            self.planes[k][1][i] = b.hi[k];
        }
        self.link[i] = id;
    }
    #[inline(always)]
    fn intersections(&self, ray: &Slabs, limit: f32) -> (u32, [f32; 4]) {
        let mut near = ray.minimum;
        let mut far = Vec4::splat(limit);
        for axis in 0..3 {
            let a = (self.planes[axis][0] - ray.origin[axis]) * ray.inverse[axis];
            let b = (self.planes[axis][1] - ray.origin[axis]) * ray.inverse[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near.cmple(far).bitmask(), near.to_array())
    }
}

#[derive(Clone, Copy)]
struct Item {
    b: Bounds,
    key: u32,
}
#[derive(Clone, Copy, Default)]
struct Bin {
    b: Bounds,
    n: usize,
}

fn bounds(set: &[Item]) -> Bounds {
    let mut b = Bounds::default();
    for e in set {
        b.include(e.b);
    }
    b
}

/// A centroid-only split performs poorly on railings beside very long
/// party walls. Charge each candidate for the surface of both child boxes.
fn split(items: &mut [Item], depth: usize) -> usize {
    let n = items.len();
    if n <= 2 {
        return n / 2;
    }
    let mut domain = Bounds::default();
    for p in items.iter() {
        domain.extend(p.b.lo + p.b.hi);
    }
    let mut best = (f32::INFINITY, 0usize, 0usize);
    let span = domain.hi - domain.lo;
    let factor = Vec3::splat(BINS as f32) / span.max(Vec3::splat(1e-12));
    let bin = |item: &Item, k: usize| {
        (((item.b.lo[k] + item.b.hi[k] - domain.lo[k]) * factor[k]) as usize).min(BINS - 1)
    };
    if n > 11 && depth < 21 {
        for axis in 0..3 {
            if span[axis] < 1e-7 {
                continue;
            }
            let mut bins = [Bin::default(); BINS];
            for e in items.iter() {
                let slot = &mut bins[bin(e, axis)];
                slot.n += 1;
                slot.b.include(e.b);
            }
            let mut area = [0.; BINS];
            let mut a = Bin::default();
            for j in (1..BINS).rev() {
                a.b.include(bins[j].b);
                a.n += bins[j].n;
                area[j] = a.n as f32 * a.b.area();
            }
            a = Bin::default();
            for j in 1..BINS {
                a.b.include(bins[j - 1].b);
                a.n += bins[j - 1].n;
                if a.n == 0 || a.n == n {
                    continue;
                }
                let cost = a.n as f32 * a.b.area() + area[j];
                if cost < best.0 {
                    best = (cost, axis, j);
                }
            }
        }
    }
    if best.0.is_finite() {
        let mut first = 0;
        let mut last = n;
        while first < last {
            if bin(&items[first], best.1) < best.2 {
                first += 1;
            } else {
                last -= 1;
                items.swap(first, last);
            }
        }
        if first > 0 && first < n {
            return first;
        }
    }
    let axis = if span.x >= span.y.max(span.z) {
        0
    } else if span.y > span.z {
        1
    } else {
        2
    };
    items.select_nth_unstable_by(n / 2, |a, b| {
        (a.b.lo[axis] + a.b.hi[axis])
            .total_cmp(&(b.b.lo[axis] + b.b.hi[axis]))
            .then(a.key.cmp(&b.key))
    });
    n / 2
}

pub(super) struct Hierarchy {
    pub bounds: Bounds,
    root: u32,
    nodes: Vec<Node>,
}
impl Hierarchy {
    /// Return the leaf order once. The caller stores payloads in this order,
    /// removing an index read for every leaf intersection.
    pub fn partition(iter: impl ExactSizeIterator<Item = Bounds>) -> (Self, Vec<u32>) {
        assert!(iter.len() < MASK as usize);
        let mut set: Vec<_> = iter
            .enumerate()
            .map(|(k, b)| Item { b, key: k as u32 })
            .collect();
        let mut nodes = Vec::with_capacity(set.len() / 8);
        let b = bounds(&set);
        let root = if set.is_empty() {
            0
        } else {
            build(&mut nodes, &mut set, 0, 0)
        };
        let order = set.iter().map(|v| v.key).collect();
        (
            Self {
                bounds: b,
                root,
                nodes,
            },
            order,
        )
    }

    /// A callback returns true for early termination, used for shadow rays.
    /// A maximum of 21 unbalanced levels then a median split bounds stack use.
    #[inline]
    pub fn walk(
        &self,
        ray: Ray,
        limit: &mut f32,
        mut test: impl FnMut(Range<usize>, &mut f32) -> bool,
    ) -> bool {
        if self.root == 0 {
            return false;
        }
        let slabs = Slabs::from(ray);
        let mut stack = [(0u32, 0f32); 128];
        let mut n = 1;
        stack[0] = (self.root, ray.min);
        while n > 0 {
            n -= 1;
            let (link, distance) = stack[n];
            if distance >= *limit {
                continue;
            }
            let count = link >> 28;
            if count > 0 {
                let start = (link & MASK) as usize;
                if test(start..start + count as usize, limit) {
                    return true;
                }
                continue;
            }
            let node = &self.nodes[(link - 1) as usize];
            let (mut mask, at) = node.intersections(&slabs, *limit);
            let bottom = n;
            while mask != 0 {
                let k = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let key = node.link[k];
                if key == 0 {
                    continue;
                }
                // Keep the nearest of these four on top of the stack.
                let mut a = n;
                while a > bottom && stack[a - 1].1 < at[k] {
                    stack[a] = stack[a - 1];
                    a -= 1;
                }
                stack[a] = (key, at[k]);
                n += 1;
            }
        }
        false
    }
}

fn build(nodes: &mut Vec<Node>, items: &mut [Item], base: usize, depth: usize) -> u32 {
    let n = items.len();
    if n <= LEAF {
        return ((n as u32) << 28) | base as u32;
    }
    let id = nodes.len();
    nodes.push(Node::default());
    let half = split(items, depth);
    let a = if half > LEAF {
        split(&mut items[..half], depth)
    } else {
        half
    };
    let b = if n - half > LEAF {
        half + split(&mut items[half..], depth)
    } else {
        n
    };
    let mut node = Node::default();
    let mut prev = 0;
    let mut used = 0;
    for j in [a, half, b, n] {
        if j > prev {
            let group = &mut items[prev..j];
            let extents = bounds(group).padded();
            let key = build(nodes, group, base + prev, depth + 1);
            node.put(used, extents, key);
            used += 1;
            prev = j;
        }
    }
    nodes[id] = node;
    id as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_pruning_of_axis_parallel_or_grazing_hits() {
        let boxes: Vec<_> = (0..2003)
            .map(|i| {
                let p = Vec3::new((i % 17) as f32 - 8., (i % 11) as f32, -(i as f32) - 1.);
                Bounds {
                    lo: p,
                    hi: p + Vec3::ONE,
                }
            })
            .collect();
        let (tree, order) = Hierarchy::partition(boxes.iter().copied());
        for x in -10..=10 {
            for y in 0..=12 {
                let mut hit = f32::INFINITY;
                let expected = boxes
                    .iter()
                    .filter(|b| {
                        b.lo.x <= x as f32
                            && b.hi.x >= x as f32
                            && b.lo.y <= y as f32
                            && b.hi.y >= y as f32
                    })
                    .map(|b| 100. - b.hi.z)
                    .fold(f32::INFINITY, f32::min);
                let r = Ray::new(Vec3::new(x as f32, y as f32, 100.), Vec3::NEG_Z);
                tree.walk(r, &mut hit, |range, best| {
                    for k in range {
                        let b = boxes[order[k] as usize];
                        if b.lo.x <= r.o.x && b.hi.x >= r.o.x && b.lo.y <= r.o.y && b.hi.y >= r.o.y
                        {
                            *best = best.min(100. - b.hi.z);
                        }
                    }
                    false
                });
                assert_eq!(hit, expected);
            }
        }
    }
    #[test]
    fn repeated_centres_do_not_break_partition_and_any_hit_stops_immediately() {
        let b = Bounds {
            lo: Vec3::ZERO,
            hi: Vec3::ONE,
        };
        let (tree, mut ids) = Hierarchy::partition((0..11111).map(|_| b));
        ids.sort_unstable();
        assert!(ids.into_iter().enumerate().all(|(i, j)| i == j as usize));
        let mut visited = 0;
        assert!(
            tree.walk(Ray::new(Vec3::splat(0.5), Vec3::X), &mut 3., |_, _| {
                visited += 1;
                true
            })
        );
        assert_eq!(visited, 1);
    }
}
