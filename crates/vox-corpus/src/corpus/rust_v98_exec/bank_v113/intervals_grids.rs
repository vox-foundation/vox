use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Interval & sweep-line tasks (24 curated)
    let intervals: &[(&str, &str, &str, &str)] = &[
        (
            "Merge overlapping or touching closed intervals `[start, end]` (`start <= end`, ignoring malformed `start > end`) and return them sorted ascending.",
            "pub fn merge_closed_intervals(intervals: &[(i64, i64)]) -> Vec<(i64, i64)>",
            "pub fn merge_closed_intervals(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {\n    let mut v: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(a, b)| a <= b).collect();\n    v.sort_unstable();\n    let mut out: Vec<(i64, i64)> = Vec::new();\n    for (s, e) in v {\n        if let Some(last) = out.last_mut() {\n            if s <= last.1 { last.1 = last.1.max(e); continue; }\n        }\n        out.push((s, e));\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(merge_closed_intervals(&[(5, 8), (1, 3), (3, 4), (6, 10)]), vec![(1, 4), (5, 10)]); } }",
        ),
        (
            "Return the total covered integer length of half-open intervals `[start, end)` (`start < end`).",
            "pub fn total_half_open_coverage(intervals: &[(i64, i64)]) -> u64",
            "pub fn total_half_open_coverage(intervals: &[(i64, i64)]) -> u64 {\n    let mut v: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(a, b)| a < b).collect();\n    v.sort_unstable();\n    let mut total = 0u64;\n    let mut cur: Option<(i64, i64)> = None;\n    for (s, e) in v {\n        match cur {\n            Some((cs, ce)) if s <= ce => cur = Some((cs, ce.max(e))),\n            Some((cs, ce)) => { total += ce.abs_diff(cs); cur = Some((s, e)); }\n            None => cur = Some((s, e)),\n        }\n    }\n    if let Some((cs, ce)) = cur { total += ce.abs_diff(cs); }\n    total\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(total_half_open_coverage(&[(0, 5), (3, 8), (10, 12)]), 10); } }",
        ),
        (
            "Return the maximum number of simultaneously active half-open intervals `[start, end)` (`start < end`) using a sweep line.",
            "pub fn max_concurrent_intervals(intervals: &[(i64, i64)]) -> usize",
            "pub fn max_concurrent_intervals(intervals: &[(i64, i64)]) -> usize {\n    let mut events: Vec<(i64, i32)> = Vec::with_capacity(intervals.len() * 2);\n    for &(s, e) in intervals {\n        if s < e { events.push((s, 1)); events.push((e, -1)); }\n    }\n    events.sort_unstable();\n    let (mut cur, mut best) = (0i32, 0i32);\n    for (_, d) in events { cur += d; best = best.max(cur); }\n    best as usize\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_concurrent_intervals(&[(0, 10), (2, 5), (5, 8), (3, 6)]), 3); } }",
        ),
        (
            "Return the gaps `(prev_end, next_start)` strictly between merged half-open intervals `[start, end)`.",
            "pub fn find_interval_gaps(intervals: &[(i64, i64)]) -> Vec<(i64, i64)>",
            "pub fn find_interval_gaps(intervals: &[(i64, i64)]) -> Vec<(i64, i64)> {\n    let mut v: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(a, b)| a < b).collect();\n    v.sort_unstable();\n    let mut merged: Vec<(i64, i64)> = Vec::new();\n    for (s, e) in v {\n        if let Some(last) = merged.last_mut() {\n            if s <= last.1 { last.1 = last.1.max(e); continue; }\n        }\n        merged.push((s, e));\n    }\n    merged.windows(2).map(|w| (w[0].1, w[1].0)).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(find_interval_gaps(&[(1, 3), (2, 4), (7, 9), (12, 15)]), vec![(4, 7), (9, 12)]); } }",
        ),
        (
            "Insert `new_iv` into a sorted, non-overlapping list of closed intervals `existing` and merge any overlaps.",
            "pub fn insert_and_merge_interval(existing: &[(i64, i64)], new_iv: (i64, i64)) -> Vec<(i64, i64)>",
            "pub fn insert_and_merge_interval(existing: &[(i64, i64)], new_iv: (i64, i64)) -> Vec<(i64, i64)> {\n    let mut out = Vec::with_capacity(existing.len() + 1);\n    let (mut ns, mut ne) = new_iv;\n    let mut placed = false;\n    for &(s, e) in existing {\n        if e < ns {\n            out.push((s, e));\n        } else if s > ne {\n            if !placed { out.push((ns, ne)); placed = true; }\n            out.push((s, e));\n        } else {\n            ns = ns.min(s); ne = ne.max(e);\n        }\n    }\n    if !placed { out.push((ns, ne)); }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(insert_and_merge_interval(&[(1, 2), (6, 9)], (2, 7)), vec![(1, 9)]); } }",
        ),
        (
            "Subtract half-open interval `cut` from sorted non-overlapping half-open intervals `base`.",
            "pub fn subtract_interval(base: &[(i64, i64)], cut: (i64, i64)) -> Vec<(i64, i64)>",
            "pub fn subtract_interval(base: &[(i64, i64)], cut: (i64, i64)) -> Vec<(i64, i64)> {\n    let (cs, ce) = cut;\n    if cs >= ce { return base.to_vec(); }\n    let mut out = Vec::new();\n    for &(s, e) in base {\n        if e <= cs || s >= ce {\n            out.push((s, e));\n        } else {\n            if s < cs { out.push((s, cs)); }\n            if e > ce { out.push((ce, e)); }\n        }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(subtract_interval(&[(0, 10), (12, 20)], (3, 15)), vec![(0, 3), (15, 20)]); } }",
        ),
        (
            "Return `true` iff the union of closed intervals `intervals` completely covers `[target_start, target_end]`.",
            "pub fn intervals_cover_target(intervals: &[(i64, i64)], target_start: i64, target_end: i64) -> bool",
            "pub fn intervals_cover_target(intervals: &[(i64, i64)], target_start: i64, target_end: i64) -> bool {\n    if target_start > target_end { return true; }\n    let mut v: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(a, b)| a <= b).collect();\n    v.sort_unstable();\n    let mut reach = target_start;\n    let mut started = false;\n    for (s, e) in v {\n        if !started {\n            if s > target_start { return false; }\n            if e >= target_start { started = true; reach = e; }\n        } else if s <= reach {\n            reach = reach.max(e);\n        } else {\n            break;\n        }\n        if started && reach >= target_end { return true; }\n    }\n    started && reach >= target_end\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(intervals_cover_target(&[(0, 4), (3, 8), (8, 10)], 1, 9)); assert!(!intervals_cover_target(&[(0, 3), (5, 10)], 1, 9)); } }",
        ),
        (
            "Return the minimum number of arrows (points) needed to pierce every closed interval `[start, end]`.",
            "pub fn min_piercing_points(intervals: &[(i64, i64)]) -> usize",
            "pub fn min_piercing_points(intervals: &[(i64, i64)]) -> usize {\n    let mut v: Vec<(i64, i64)> = intervals.iter().copied().filter(|&(a, b)| a <= b).collect();\n    if v.is_empty() { return 0; }\n    v.sort_unstable_by_key(|&(_, e)| e);\n    let mut arrows = 1usize;\n    let mut pos = v[0].1;\n    for &(s, e) in &v[1..] {\n        if s > pos { arrows += 1; pos = e; }\n    }\n    arrows\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_piercing_points(&[(10,16),(2,8),(1,6),(7,12)]), 2); } }",
        ),
        (
            "Compute the intersection area of two axis-aligned rectangles `(x1, y1, x2, y2)` (`x1 <= x2, y1 <= y2`). Return `0` if disjoint.",
            "pub fn rect_intersection_area(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> u64",
            "pub fn rect_intersection_area(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> u64 {\n    let x_lo = a.0.max(b.0);\n    let x_hi = a.2.min(b.2);\n    let y_lo = a.1.max(b.1);\n    let y_hi = a.3.min(b.3);\n    if x_lo >= x_hi || y_lo >= y_hi { return 0; }\n    x_hi.abs_diff(x_lo) * y_hi.abs_diff(y_lo)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(rect_intersection_area((0,0,4,4), (2,2,6,6)), 4); assert_eq!(rect_intersection_area((0,0,1,1), (2,2,3,3)), 0); } }",
        ),
        (
            "Compute the axis-aligned bounding box `(min_x, min_y, max_x, max_y)` of `points: &[(i64, i64)]`, or `None` if empty.",
            "pub fn bounding_box_2d(points: &[(i64, i64)]) -> Option<(i64, i64, i64, i64)>",
            "pub fn bounding_box_2d(points: &[(i64, i64)]) -> Option<(i64, i64, i64, i64)> {\n    let (&(x0, y0), rest) = points.split_first()?;\n    let (mut min_x, mut min_y, mut max_x, mut max_y) = (x0, y0, x0, y0);\n    for &(x, y) in rest {\n        min_x = min_x.min(x); max_x = max_x.max(x);\n        min_y = min_y.min(y); max_y = max_y.max(y);\n    }\n    Some((min_x, min_y, max_x, max_y))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(bounding_box_2d(&[(1,5),(-2,3),(4,-1)]), Some((-2,-1,4,5))); assert_eq!(bounding_box_2d(&[]), None); } }",
        ),
        (
            "Compress `xs: &[i64]` into 0-based dense ranks preserving relative order (`rank(a) < rank(b)` iff `a < b`).",
            "pub fn coordinate_compress(xs: &[i64]) -> Vec<usize>",
            "pub fn coordinate_compress(xs: &[i64]) -> Vec<usize> {\n    let mut uniq = xs.to_vec();\n    uniq.sort_unstable();\n    uniq.dedup();\n    xs.iter().map(|x| uniq.binary_search(x).unwrap()).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(coordinate_compress(&[100, -5, 100, 42]), vec![2, 0, 2, 1]); } }",
        ),
        (
            "Rotate an `n x n` square matrix `grid` 90 degrees clockwise, returning `None` if not square.",
            "pub fn rotate_matrix_cw(grid: &[Vec<i64>]) -> Option<Vec<Vec<i64>>>",
            "pub fn rotate_matrix_cw(grid: &[Vec<i64>]) -> Option<Vec<Vec<i64>>> {\n    let n = grid.len();\n    if grid.iter().any(|r| r.len() != n) { return None; }\n    let mut out = vec![vec![0i64; n]; n];\n    for r in 0..n { for c in 0..n { out[c][n - 1 - r] = grid[r][c]; } }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(rotate_matrix_cw(&[vec![1,2],vec![3,4]]), Some(vec![vec![3,1],vec![4,2]])); } }",
        ),
        (
            "Return the elements of a rectangular `grid` in clockwise spiral order.",
            "pub fn spiral_order_grid(grid: &[Vec<i64>]) -> Vec<i64>",
            "pub fn spiral_order_grid(grid: &[Vec<i64>]) -> Vec<i64> {\n    if grid.is_empty() || grid[0].is_empty() { return Vec::new(); }\n    let (mut top, mut bot) = (0usize, grid.len() - 1);\n    let (mut left, mut right) = (0usize, grid[0].len() - 1);\n    let mut out = Vec::with_capacity(grid.len() * grid[0].len());\n    loop {\n        for c in left..=right { out.push(grid[top][c]); }\n        if top == bot { break; } top += 1;\n        for r in top..=bot { out.push(grid[r][right]); }\n        if left == right { break; } right -= 1;\n        for c in (left..=right).rev() { out.push(grid[bot][c]); }\n        if top == bot { break; } bot -= 1;\n        for r in (top..=bot).rev() { out.push(grid[r][left]); }\n        if left == right { break; } left += 1;\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(spiral_order_grid(&[vec![1,2,3],vec![4,5,6],vec![7,8,9]]), vec![1,2,3,6,9,8,7,4,5]); } }",
        ),
        (
            "Count 4-connected islands of `1`s in a binary grid `grid: &[Vec<u8>]` using iterative DFS.",
            "pub fn count_grid_islands(grid: &[Vec<u8>]) -> usize",
            "pub fn count_grid_islands(grid: &[Vec<u8>]) -> usize {\n    let rows = grid.len();\n    if rows == 0 { return 0; }\n    let cols = grid[0].len();\n    let mut vis = vec![vec![false; cols]; rows];\n    let mut count = 0usize;\n    for r in 0..rows {\n        for c in 0..cols {\n            if grid[r][c] == 1 && !vis[r][c] {\n                count += 1;\n                let mut stack = vec![(r, c)];\n                vis[r][c] = true;\n                while let Some((cr, cc)) = stack.pop() {\n                    for (dr, dc) in [(-1isize,0),(1,0),(0,-1),(0,1)] {\n                        let (nr, nc) = (cr as isize + dr, cc as isize + dc);\n                        if nr >= 0 && nc >= 0 && (nr as usize) < rows && (nc as usize) < cols {\n                            let (ur, uc) = (nr as usize, nc as usize);\n                            if grid[ur][uc] == 1 && !vis[ur][uc] { vis[ur][uc] = true; stack.push((ur, uc)); }\n                        }\n                    }\n                }\n            }\n        }\n    }\n    count\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_grid_islands(&[vec![1,1,0],vec![0,1,0],vec![1,0,1]]), 3); } }",
        ),
        (
            "Compute the 2D prefix-sum table `P` of size `(rows+1) x (cols+1)` for a rectangular `grid: &[Vec<i64>]`.",
            "pub fn build_2d_prefix_sums(grid: &[Vec<i64>]) -> Vec<Vec<i64>>",
            "pub fn build_2d_prefix_sums(grid: &[Vec<i64>]) -> Vec<Vec<i64>> {\n    let rows = grid.len();\n    let cols = grid.first().map_or(0, Vec::len);\n    let mut p = vec![vec![0i64; cols + 1]; rows + 1];\n    for r in 0..rows {\n        for c in 0..cols {\n            p[r + 1][c + 1] = grid[r][c] + p[r][c + 1] + p[r + 1][c] - p[r][c];\n        }\n    }\n    p\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let p = build_2d_prefix_sums(&[vec![1,2],vec![3,4]]); assert_eq!(p[2][2], 10); assert_eq!(p[1][2], 3); } }",
        ),
        (
            "Return the shortest 4-directional path length from `(0, 0)` to `(rows-1, cols-1)` in a binary grid where `0` is open and `1` is blocked, or `None` if unreachable.",
            "pub fn shortest_grid_path_bfs(grid: &[Vec<u8>]) -> Option<usize>",
            "pub fn shortest_grid_path_bfs(grid: &[Vec<u8>]) -> Option<usize> {\n    let rows = grid.len();\n    if rows == 0 || grid[0].is_empty() { return None; }\n    let cols = grid[0].len();\n    if grid[0][0] != 0 || grid[rows - 1][cols - 1] != 0 { return None; }\n    let mut dist = vec![vec![usize::MAX; cols]; rows];\n    let mut q = std::collections::VecDeque::new();\n    dist[0][0] = 0;\n    q.push_back((0usize, 0usize));\n    while let Some((r, c)) = q.pop_front() {\n        if r == rows - 1 && c == cols - 1 { return Some(dist[r][c]); }\n        for (dr, dc) in [(-1isize,0),(1,0),(0,-1),(0,1)] {\n            let (nr, nc) = (r as isize + dr, c as isize + dc);\n            if nr >= 0 && nc >= 0 && (nr as usize) < rows && (nc as usize) < cols {\n                let (ur, uc) = (nr as usize, nc as usize);\n                if grid[ur][uc] == 0 && dist[ur][uc] == usize::MAX {\n                    dist[ur][uc] = dist[r][c] + 1;\n                    q.push_back((ur, uc));\n                }\n            }\n        }\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(shortest_grid_path_bfs(&[vec![0,1,0],vec![0,0,0],vec![1,1,0]]), Some(4)); assert_eq!(shortest_grid_path_bfs(&[vec![0,1],vec![1,0]]), None); } }",
        ),
        (
            "Return the area of the largest 4-connected island of `1`s in `grid: &[Vec<u8>]` (`0` if none).",
            "pub fn max_island_area(grid: &[Vec<u8>]) -> usize",
            "pub fn max_island_area(grid: &[Vec<u8>]) -> usize {\n    let rows = grid.len();\n    if rows == 0 { return 0; }\n    let cols = grid[0].len();\n    let mut vis = vec![vec![false; cols]; rows];\n    let mut best = 0usize;\n    for r in 0..rows {\n        for c in 0..cols {\n            if grid[r][c] == 1 && !vis[r][c] {\n                let mut stack = vec![(r, c)];\n                vis[r][c] = true;\n                let mut area = 0usize;\n                while let Some((cr, cc)) = stack.pop() {\n                    area += 1;\n                    for (dr, dc) in [(-1isize,0),(1,0),(0,-1),(0,1)] {\n                        let (nr, nc) = (cr as isize + dr, cc as isize + dc);\n                        if nr >= 0 && nc >= 0 && (nr as usize) < rows && (nc as usize) < cols {\n                            let (ur, uc) = (nr as usize, nc as usize);\n                            if grid[ur][uc] == 1 && !vis[ur][uc] { vis[ur][uc] = true; stack.push((ur, uc)); }\n                        }\n                    }\n                }\n                best = best.max(area);\n            }\n        }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_island_area(&[vec![1,0,1],vec![1,1,0],vec![0,0,1]]), 3); } }",
        ),
        (
            "Compute the Manhattan distance between the centroids (integer floor average of row and column) of `1` cells and `2` cells in `grid: &[Vec<u8>]`, returning `None` if either label is absent.",
            "pub fn grid_label_centroid_manhattan(grid: &[Vec<u8>]) -> Option<usize>",
            "pub fn grid_label_centroid_manhattan(grid: &[Vec<u8>]) -> Option<usize> {\n    let (mut r1, mut c1, mut n1) = (0usize, 0usize, 0usize);\n    let (mut r2, mut c2, mut n2) = (0usize, 0usize, 0usize);\n    for (r, row) in grid.iter().enumerate() {\n        for (c, &v) in row.iter().enumerate() {\n            if v == 1 { r1 += r; c1 += c; n1 += 1; }\n            else if v == 2 { r2 += r; c2 += c; n2 += 1; }\n        }\n    }\n    if n1 == 0 || n2 == 0 { return None; }\n    Some((r1 / n1).abs_diff(r2 / n2) + (c1 / n1).abs_diff(c2 / n2))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(grid_label_centroid_manhattan(&[vec![1,0,0],vec![0,0,0],vec![0,0,2]]), Some(4)); assert_eq!(grid_label_centroid_manhattan(&[vec![1,0]]), None); } }",
        ),
        (
            "Return all saddle points `(row, col)` in a rectangular grid where `grid[r][c]` is the minimum in its row and maximum in its column.",
            "pub fn find_saddle_points(grid: &[Vec<i64>]) -> Vec<(usize, usize)>",
            "pub fn find_saddle_points(grid: &[Vec<i64>]) -> Vec<(usize, usize)> {\n    if grid.is_empty() || grid[0].is_empty() { return Vec::new(); }\n    let rows = grid.len();\n    let cols = grid[0].len();\n    let row_min: Vec<i64> = grid.iter().map(|r| *r.iter().min().unwrap()).collect();\n    let col_max: Vec<i64> = (0..cols).map(|c| (0..rows).map(|r| grid[r][c]).max().unwrap()).collect();\n    let mut out = Vec::new();\n    for r in 0..rows { for c in 0..cols { if grid[r][c] == row_min[r] && grid[r][c] == col_max[c] { out.push((r, c)); } } }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(find_saddle_points(&[vec![3,7,8],vec![9,11,13],vec![15,16,17]]), vec![(2, 0)]); } }",
        ),
        (
            "Compute the Manhattan perimeter of all `1` cells in a binary `grid: &[Vec<u8>]`.",
            "pub fn island_perimeter(grid: &[Vec<u8>]) -> usize",
            "pub fn island_perimeter(grid: &[Vec<u8>]) -> usize {\n    let rows = grid.len();\n    if rows == 0 { return 0; }\n    let cols = grid[0].len();\n    let mut p = 0usize;\n    for r in 0..rows {\n        for c in 0..cols {\n            if grid[r][c] == 1 {\n                p += 4;\n                if r > 0 && grid[r - 1][c] == 1 { p -= 2; }\n                if c > 0 && grid[r][c - 1] == 1 { p -= 2; }\n            }\n        }\n    }\n    p\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(island_perimeter(&[vec![0,1,0],vec![1,1,1],vec![0,1,0]]), 12); } }",
        ),
        (
            "Return `true` iff `grid` is a valid Toeplitz matrix (every top-left to bottom-right diagonal has constant values).",
            "pub fn is_toeplitz_matrix(grid: &[Vec<i64>]) -> bool",
            "pub fn is_toeplitz_matrix(grid: &[Vec<i64>]) -> bool {\n    for r in 1..grid.len() {\n        for c in 1..grid[r].len() {\n            if grid[r][c] != grid[r - 1][c - 1] { return false; }\n        }\n    }\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_toeplitz_matrix(&[vec![1,2,3],vec![4,1,2],vec![5,4,1]])); assert!(!is_toeplitz_matrix(&[vec![1,2],vec![2,2]])); } }",
        ),
        (
            "Compute the row-wise sums of `grid: &[Vec<i64>]` and return the index of the row with the largest sum (tie -> smallest index), or `None` if empty.",
            "pub fn max_sum_row_index(grid: &[Vec<i64>]) -> Option<usize>",
            "pub fn max_sum_row_index(grid: &[Vec<i64>]) -> Option<usize> {\n    let mut best: Option<(usize, i64)> = None;\n    for (i, row) in grid.iter().enumerate() {\n        let s: i64 = row.iter().copied().sum();\n        if best.is_none_or(|(_, bs)| s > bs) { best = Some((i, s)); }\n    }\n    best.map(|(i, _)| i)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(max_sum_row_index(&[vec![1,2], vec![5,1], vec![3,3]]), Some(1)); assert_eq!(max_sum_row_index(&[]), None); } }",
        ),
        (
            "Multiply two compatible matrices `a` (`m x k`) and `b` (`k x n`), returning `None` if dimensions are empty or incompatible.",
            "pub fn matmul_i64(a: &[Vec<i64>], b: &[Vec<i64>]) -> Option<Vec<Vec<i64>>>",
            "pub fn matmul_i64(a: &[Vec<i64>], b: &[Vec<i64>]) -> Option<Vec<Vec<i64>>> {\n    if a.is_empty() || b.is_empty() { return None; }\n    let k = a[0].len();\n    let n = b[0].len();\n    if k == 0 || n == 0 || b.len() != k || a.iter().any(|r| r.len() != k) || b.iter().any(|r| r.len() != n) { return None; }\n    let mut out = vec![vec![0i64; n]; a.len()];\n    for i in 0..a.len() {\n        for t in 0..k {\n            for j in 0..n { out[i][j] += a[i][t] * b[t][j]; }\n        }\n    }\n    Some(out)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(matmul_i64(&[vec![1,2],vec![3,4]], &[vec![2,0],vec![1,2]]), Some(vec![vec![4,4],vec![10,8]])); } }",
        ),
        (
            "Return the Manhattan distance between the closest pair of distinct points in `points: &[(i64, i64)]`, or `None` if fewer than 2 points.",
            "pub fn min_manhattan_pair(points: &[(i64, i64)]) -> Option<u64>",
            "pub fn min_manhattan_pair(points: &[(i64, i64)]) -> Option<u64> {\n    if points.len() < 2 { return None; }\n    let mut best = u64::MAX;\n    for i in 0..points.len() {\n        for j in (i + 1)..points.len() {\n            let d = points[i].0.abs_diff(points[j].0) + points[i].1.abs_diff(points[j].1);\n            best = best.min(d);\n        }\n    }\n    Some(best)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_manhattan_pair(&[(0,0),(3,4),(1,1)]), Some(2)); assert_eq!(min_manhattan_pair(&[(0,0)]), None); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in intervals {
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 2. Parametric grid/geometry/interval queries (56 tasks: 14 patterns x 4 scales)
    for (scale, sname) in [(2i64, "s2"), (4, "s4"), (8, "s8"), (10, "s10")] {
        let fn_pad = format!("expand_intervals_by_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Expand each closed interval `(a, b)` by `{scale}` on both ends `(a - {scale}, b + {scale})` and merge overlapping results."),
            format!("pub fn {fn_pad}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_pad}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    let mut v: Vec<(i64, i64)> = ivs.iter().map(|&(a, b)| (a.saturating_sub({scale}), b.saturating_add({scale}))).collect();\n    v.sort_unstable();\n    let mut out: Vec<(i64, i64)> = Vec::new();\n    for (s, e) in v {{\n        if let Some(last) = out.last_mut() {{ if s <= last.1 {{ last.1 = last.1.max(e); continue; }} }}\n        out.push((s, e));\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pad}(&[(10, 10)]), vec![(10 - {scale}, 10 + {scale})]); }} }}"),
        ));
        seq += 1;

        let fn_len = format!("filter_intervals_len_ge_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Keep only half-open intervals `(a, b)` with `b - a >= {scale}` in their original order."),
            format!("pub fn {fn_len}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_len}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    ivs.iter().copied().filter(|&(a, b)| b > a && b - a >= {scale}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_len}(&[(0, 1), (0, {scale})]), vec![(0, {scale})]); }} }}"),
        ));
        seq += 1;

        let fn_pts = format!("count_points_within_radius_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Count 2D integer points `(x, y)` whose squared Euclidean distance from the origin is `<= {scale} * {scale}`."),
            format!("pub fn {fn_pts}(pts: &[(i64, i64)]) -> usize"),
            format!("pub fn {fn_pts}(pts: &[(i64, i64)]) -> usize {{\n    let r2 = ({scale}i128) * ({scale}i128);\n    pts.iter().filter(|&&(x, y)| (x as i128) * (x as i128) + (y as i128) * (y as i128) <= r2).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_pts}(&[(0, 0), ({scale}, 0), ({scale}, {scale})]), 2); }} }}"),
        ));
        seq += 1;

        let fn_snap = format!("snap_points_grid_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Snap every 2D point `(x, y)` down to its `{scale} x {scale}` Euclidean grid cell `(x.div_euclid({scale}), y.div_euclid({scale}))`."),
            format!("pub fn {fn_snap}(pts: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_snap}(pts: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    pts.iter().map(|&(x, y)| (x.div_euclid({scale}), y.div_euclid({scale}))).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_snap}(&[(-1, {scale})]), vec![(-1, 1)]); }} }}"),
        ));
        seq += 1;

        let fn_clamp = format!("clamp_box_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Clamp each 2D point `(x, y)` into the square `[-{scale}, {scale}] x [-{scale}, {scale}]`."),
            format!("pub fn {fn_clamp}(pts: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_clamp}(pts: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    pts.iter().map(|&(x, y)| (x.clamp(-{scale}, {scale}), y.clamp(-{scale}, {scale}))).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_clamp}(&[(100, -100)]), vec![({scale}, -{scale})]); }} }}"),
        ));
        seq += 1;

        let fn_diag = format!("diagonal_band_sum_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Sum all entries `grid[r][c]` where `r.abs_diff(c) <= {scale}`."),
            format!("pub fn {fn_diag}(grid: &[Vec<i64>]) -> i64"),
            format!("pub fn {fn_diag}(grid: &[Vec<i64>]) -> i64 {{\n    let mut s = 0i64;\n    for (r, row) in grid.iter().enumerate() {{\n        for (c, &v) in row.iter().enumerate() {{\n            if r.abs_diff(c) <= {scale} as usize {{ s += v; }}\n        }}\n    }}\n    s\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_diag}(&[vec![1,2], vec![3,4]]), 10); }} }}"),
        ));
        seq += 1;

        let fn_cnt = format!("count_grid_ge_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Count cells in `grid: &[Vec<i64>]` whose value is `>= {scale}`."),
            format!("pub fn {fn_cnt}(grid: &[Vec<i64>]) -> usize"),
            format!("pub fn {fn_cnt}(grid: &[Vec<i64>]) -> usize {{\n    grid.iter().flat_map(|r| r.iter()).filter(|&&v| v >= {scale}).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_cnt}(&[vec![0, {scale}], vec![{scale} + 1, -1]]), 2); }} }}"),
        ));
        seq += 1;

        let fn_sh = format!("shift_intervals_by_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Shift every interval `(a, b)` right by `+{scale}` using saturating addition."),
            format!("pub fn {fn_sh}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_sh}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    ivs.iter().map(|&(a, b)| (a.saturating_add({scale}), b.saturating_add({scale}))).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_sh}(&[(1, 3)]), vec![(1 + {scale}, 3 + {scale})]); }} }}"),
        ));
        seq += 1;

        let fn_hits = format!("count_intervals_containing_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Count how many closed intervals `(a, b)` contain the point `{scale}` (`a <= {scale} && {scale} <= b`)."),
            format!("pub fn {fn_hits}(ivs: &[(i64, i64)]) -> usize"),
            format!("pub fn {fn_hits}(ivs: &[(i64, i64)]) -> usize {{\n    ivs.iter().filter(|&&(a, b)| a <= {scale} && {scale} <= b).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_hits}(&[(0, {scale}), ({scale} + 1, 100)]), 1); }} }}"),
        ));
        seq += 1;

        let fn_man = format!("manhattan_ball_count_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Count points `(x, y)` with `x.unsigned_abs() + y.unsigned_abs() <= {scale}`."),
            format!("pub fn {fn_man}(pts: &[(i64, i64)]) -> usize"),
            format!("pub fn {fn_man}(pts: &[(i64, i64)]) -> usize {{\n    pts.iter().filter(|&&(x, y)| x.unsigned_abs().saturating_add(y.unsigned_abs()) <= {scale} as u64).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_man}(&[(0, 0), ({scale}, 0), ({scale}, 1)]), 2); }} }}"),
        ));
        seq += 1;

        let fn_scale = format!("scale_grid_by_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Return a new 2D grid with every cell multiplied by `{scale}` using saturating multiplication."),
            format!("pub fn {fn_scale}(grid: &[Vec<i64>]) -> Vec<Vec<i64>>"),
            format!("pub fn {fn_scale}(grid: &[Vec<i64>]) -> Vec<Vec<i64>> {{\n    grid.iter().map(|r| r.iter().map(|&v| v.saturating_mul({scale})).collect()).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_scale}(&[vec![1, 2]]), vec![vec![{scale}, 2 * {scale}]]); }} }}"),
        ));
        seq += 1;

        let fn_bord = format!("border_ring_sum_min_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Sum all border cells of a rectangular `grid` that are `>= {scale}` (without double-counting corners)."),
            format!("pub fn {fn_bord}(grid: &[Vec<i64>]) -> i64"),
            format!("pub fn {fn_bord}(grid: &[Vec<i64>]) -> i64 {{\n    let rows = grid.len();\n    if rows == 0 {{ return 0; }}\n    let mut sum = 0i64;\n    for (r, row) in grid.iter().enumerate() {{\n        let cols = row.len();\n        for (c, &v) in row.iter().enumerate() {{\n            if (r == 0 || r + 1 == rows || c == 0 || c + 1 == cols) && v >= {scale} {{ sum += v; }}\n        }}\n    }}\n    sum\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_bord}(&[vec![{scale}, 0], vec![0, {scale}]]), 2 * {scale}); }} }}"),
        ));
        seq += 1;

        let fn_step = format!("quantize_intervals_{sname}");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Quantize each interval `(a, b)` to `(a.div_euclid({scale}), b.div_euclid({scale}))`."),
            format!("pub fn {fn_step}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_step}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    ivs.iter().map(|&(a, b)| (a.div_euclid({scale}), b.div_euclid({scale}))).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_step}(&[(0, {scale} * 2)]), vec![(0, 2)]); }} }}"),
        ));
        seq += 1;

        let fn_clip = format!("clip_intervals_0_to_{sname}0");
        out.push(cand(
            format!("rv113_ivg_{seq:03}"),
            "v113_intervals_grids",
            format!("Clip each half-open interval `(a, b)` to `[0, {scale}0)`, dropping any interval that becomes empty."),
            format!("pub fn {fn_clip}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)>"),
            format!("pub fn {fn_clip}(ivs: &[(i64, i64)]) -> Vec<(i64, i64)> {{\n    let hi = {scale} * 10;\n    ivs.iter().filter_map(|&(a, b)| {{ let s = a.max(0); let e = b.min(hi); (s < e).then_some((s, e)) }}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_clip}(&[(-5, 5), (1000, 2000)]), vec![(0, 5)]); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
