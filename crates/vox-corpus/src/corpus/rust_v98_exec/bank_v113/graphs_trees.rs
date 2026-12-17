use super::{ExecRustCandidate, cand};

pub fn tasks() -> Vec<ExecRustCandidate> {
    let mut out = Vec::with_capacity(80);
    let mut seq = 1usize;

    // 1. Core graph, DSU, MST, Dijkstra, Topo, Trie, & Heap algorithms (24 curated)
    let core: &[(&str, &str, &str, &str)] = &[
        (
            "Count the number of connected components in an undirected graph with `n` vertices (`0..n`) and edge list `edges: &[(usize, usize)]` using Union-Find (DSU).",
            "pub fn count_connected_components(n: usize, edges: &[(usize, usize)]) -> usize",
            "pub fn count_connected_components(n: usize, edges: &[(usize, usize)]) -> usize {\n    let mut parent: Vec<usize> = (0..n).collect();\n    fn find(p: &mut [usize], mut x: usize) -> usize { while p[x] != x { p[x] = p[p[x]]; x = p[x]; } x }\n    let mut comps = n;\n    for &(u, v) in edges {\n        if u < n && v < n {\n            let (ru, rv) = (find(&mut parent, u), find(&mut parent, v));\n            if ru != rv { parent[ru] = rv; comps -= 1; }\n        }\n    }\n    comps\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_connected_components(5, &[(0,1),(1,2),(3,4)]), 2); assert_eq!(count_connected_components(0, &[]), 0); } }",
        ),
        (
            "Compute unweighted shortest path distances from `src` to every node `0..n` in a directed graph via BFS (`None` if unreachable).",
            "pub fn bfs_shortest_distances(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<Option<usize>>",
            "pub fn bfs_shortest_distances(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<Option<usize>> {\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); } }\n    let mut dist = vec![None; n];\n    if src >= n { return dist; }\n    let mut q = std::collections::VecDeque::new();\n    dist[src] = Some(0);\n    q.push_back(src);\n    while let Some(u) = q.pop_front() {\n        let d = dist[u].unwrap();\n        for &v in &adj[u] {\n            if dist[v].is_none() { dist[v] = Some(d + 1); q.push_back(v); }\n        }\n    }\n    dist\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(bfs_shortest_distances(4, &[(0,1),(1,2),(0,2)], 0), vec![Some(0), Some(1), Some(1), None]); } }",
        ),
        (
            "Compute single-source shortest path distances in a non-negative weighted directed graph (`(u, v, w)`) from `src` using Dijkstra's algorithm (`BinaryHeap` + `Reverse`).",
            "pub fn dijkstra_distances(n: usize, edges: &[(usize, usize, u64)], src: usize) -> Vec<Option<u64>>",
            "pub fn dijkstra_distances(n: usize, edges: &[(usize, usize, u64)], src: usize) -> Vec<Option<u64>> {\n    use std::cmp::Reverse;\n    use std::collections::BinaryHeap;\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v, w) in edges { if u < n && v < n { adj[u].push((v, w)); } }\n    let mut dist = vec![None; n];\n    if src >= n { return dist; }\n    let mut heap = BinaryHeap::new();\n    dist[src] = Some(0);\n    heap.push(Reverse((0u64, src)));\n    while let Some(Reverse((d, u))) = heap.pop() {\n        if dist[u].is_some_and(|best| d > best) { continue; }\n        for &(v, w) in &adj[u] {\n            let nd = d.saturating_add(w);\n            if dist[v].is_none_or(|best| nd < best) {\n                dist[v] = Some(nd);\n                heap.push(Reverse((nd, v)));\n            }\n        }\n    }\n    dist\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(dijkstra_distances(4, &[(0,1,5),(0,2,1),(2,1,2),(1,3,1)], 0), vec![Some(0), Some(3), Some(1), Some(4)]); } }",
        ),
        (
            "Return the lexicographically smallest topological ordering of a DAG with `n` vertices and directed edges `edges`, or `None` if a cycle exists (Kahn's algorithm with min-heap).",
            "pub fn lex_topo_sort(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>>",
            "pub fn lex_topo_sort(n: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {\n    use std::cmp::Reverse;\n    use std::collections::BinaryHeap;\n    let mut adj = vec![Vec::new(); n];\n    let mut indeg = vec![0usize; n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); indeg[v] += 1; } }\n    let mut heap: BinaryHeap<Reverse<usize>> = (0..n).filter(|&i| indeg[i] == 0).map(Reverse).collect();\n    let mut order = Vec::with_capacity(n);\n    while let Some(Reverse(u)) = heap.pop() {\n        order.push(u);\n        for &v in &adj[u] {\n            indeg[v] -= 1;\n            if indeg[v] == 0 { heap.push(Reverse(v)); }\n        }\n    }\n    (order.len() == n).then_some(order)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(lex_topo_sort(4, &[(2,0),(2,1),(1,3)]), Some(vec![2,0,1,3])); assert_eq!(lex_topo_sort(2, &[(0,1),(1,0)]), None); } }",
        ),
        (
            "Return `true` iff a directed graph with `n` nodes and `edges` contains at least one cycle.",
            "pub fn has_directed_cycle(n: usize, edges: &[(usize, usize)]) -> bool",
            "pub fn has_directed_cycle(n: usize, edges: &[(usize, usize)]) -> bool {\n    let mut adj = vec![Vec::new(); n];\n    let mut indeg = vec![0usize; n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); indeg[v] += 1; } }\n    let mut q: std::collections::VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();\n    let mut seen = 0usize;\n    while let Some(u) = q.pop_front() {\n        seen += 1;\n        for &v in &adj[u] { indeg[v] -= 1; if indeg[v] == 0 { q.push_back(v); } }\n    }\n    seen < n\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(has_directed_cycle(3, &[(0,1),(1,2),(2,0)])); assert!(!has_directed_cycle(3, &[(0,1),(1,2)])); } }",
        ),
        (
            "Return the total weight of a Minimum Spanning Tree of an undirected weighted graph `(u, v, w)` with `n` vertices, or `None` if disconnected.",
            "pub fn mst_total_weight(n: usize, edges: &[(usize, usize, u64)]) -> Option<u64>",
            "pub fn mst_total_weight(n: usize, edges: &[(usize, usize, u64)]) -> Option<u64> {\n    if n <= 1 { return Some(0); }\n    let mut es: Vec<(u64, usize, usize)> = edges.iter().filter(|&&(u, v, _)| u < n && v < n).map(|&(u, v, w)| (w, u, v)).collect();\n    es.sort_unstable();\n    let mut parent: Vec<usize> = (0..n).collect();\n    fn find(p: &mut [usize], mut x: usize) -> usize { while p[x] != x { p[x] = p[p[x]]; x = p[x]; } x }\n    let (mut total, mut used) = (0u64, 0usize);\n    for (w, u, v) in es {\n        let (ru, rv) = (find(&mut parent, u), find(&mut parent, v));\n        if ru != rv { parent[ru] = rv; total += w; used += 1; if used == n - 1 { return Some(total); } }\n    }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(mst_total_weight(4, &[(0,1,1),(1,2,2),(0,2,5),(2,3,3)]), Some(6)); assert_eq!(mst_total_weight(3, &[(0,1,1)]), None); } }",
        ),
        (
            "Return `true` iff an undirected graph with `n` vertices and `edges` is a valid tree (connected and acyclic).",
            "pub fn is_valid_tree(n: usize, edges: &[(usize, usize)]) -> bool",
            "pub fn is_valid_tree(n: usize, edges: &[(usize, usize)]) -> bool {\n    if n == 0 { return false; }\n    if edges.len() != n - 1 { return false; }\n    let mut parent: Vec<usize> = (0..n).collect();\n    fn find(p: &mut [usize], mut x: usize) -> usize { while p[x] != x { p[x] = p[p[x]]; x = p[x]; } x }\n    for &(u, v) in edges {\n        if u >= n || v >= n { return false; }\n        let (ru, rv) = (find(&mut parent, u), find(&mut parent, v));\n        if ru == rv { return false; }\n        parent[ru] = rv;\n    }\n    true\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_valid_tree(4, &[(0,1),(1,2),(1,3)])); assert!(!is_valid_tree(4, &[(0,1),(1,2),(2,0)])); } }",
        ),
        (
            "Compute the diameter (longest shortest-path distance in edges) of a tree with `n` vertices (`0` for `n <= 1`).",
            "pub fn tree_diameter_edges(n: usize, edges: &[(usize, usize)]) -> usize",
            "pub fn tree_diameter_edges(n: usize, edges: &[(usize, usize)]) -> usize {\n    if n <= 1 { return 0; }\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); adj[v].push(u); } }\n    let bfs = |start: usize| -> (usize, usize) {\n        let mut dist = vec![usize::MAX; n];\n        let mut q = std::collections::VecDeque::new();\n        dist[start] = 0; q.push_back(start);\n        let mut far = (start, 0usize);\n        while let Some(u) = q.pop_front() {\n            if dist[u] > far.1 { far = (u, dist[u]); }\n            for &v in &adj[u] { if dist[v] == usize::MAX { dist[v] = dist[u] + 1; q.push_back(v); } }\n        }\n        far\n    };\n    let (a, _) = bfs(0);\n    bfs(a).1\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(tree_diameter_edges(5, &[(0,1),(1,2),(2,3),(1,4)]), 3); } }",
        ),
        (
            "Return the number of nodes reachable from `src` in a directed graph (including `src` if `src < n`).",
            "pub fn count_reachable_nodes(n: usize, edges: &[(usize, usize)], src: usize) -> usize",
            "pub fn count_reachable_nodes(n: usize, edges: &[(usize, usize)], src: usize) -> usize {\n    if src >= n { return 0; }\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); } }\n    let mut vis = vec![false; n];\n    let mut stack = vec![src];\n    vis[src] = true;\n    let mut count = 0usize;\n    while let Some(u) = stack.pop() {\n        count += 1;\n        for &v in &adj[u] { if !vis[v] { vis[v] = true; stack.push(v); } }\n    }\n    count\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_reachable_nodes(5, &[(0,1),(1,2),(3,4)], 0), 3); } }",
        ),
        (
            "Count strongly connected components (SCCs) in a directed graph using Kosaraju's algorithm.",
            "pub fn count_sccs_kosaraju(n: usize, edges: &[(usize, usize)]) -> usize",
            "pub fn count_sccs_kosaraju(n: usize, edges: &[(usize, usize)]) -> usize {\n    let mut adj = vec![Vec::new(); n];\n    let mut radj = vec![Vec::new(); n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); radj[v].push(u); } }\n    let mut vis = vec![false; n];\n    let mut order = Vec::with_capacity(n);\n    fn dfs1(u: usize, adj: &[Vec<usize>], vis: &mut [bool], order: &mut Vec<usize>) {\n        vis[u] = true;\n        for &v in &adj[u] { if !vis[v] { dfs1(v, adj, vis, order); } }\n        order.push(u);\n    }\n    for i in 0..n { if !vis[i] { dfs1(i, &adj, &mut vis, &mut order); } }\n    vis.fill(false);\n    let mut sccs = 0usize;\n    for &u in order.iter().rev() {\n        if !vis[u] {\n            sccs += 1;\n            let mut st = vec![u];\n            vis[u] = true;\n            while let Some(x) = st.pop() { for &y in &radj[x] { if !vis[y] { vis[y] = true; st.push(y); } } }\n        }\n    }\n    sccs\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_sccs_kosaraju(4, &[(0,1),(1,0),(1,2),(2,3)]), 3); } }",
        ),
        (
            "Compute `(in_degree, out_degree)` for every node `0..n` in a directed graph.",
            "pub fn node_in_out_degrees(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)>",
            "pub fn node_in_out_degrees(n: usize, edges: &[(usize, usize)]) -> Vec<(usize, usize)> {\n    let mut deg = vec![(0usize, 0usize); n];\n    for &(u, v) in edges { if u < n && v < n { deg[u].1 += 1; deg[v].0 += 1; } }\n    deg\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(node_in_out_degrees(3, &[(0,1),(0,2),(1,2)]), vec![(0,2),(1,1),(2,0)]); } }",
        ),
        (
            "Find all source nodes (in-degree `0`) and sink nodes (out-degree `0`) in a directed graph of `n` nodes, returned as `(sources, sinks)` sorted ascending.",
            "pub fn graph_sources_and_sinks(n: usize, edges: &[(usize, usize)]) -> (Vec<usize>, Vec<usize>)",
            "pub fn graph_sources_and_sinks(n: usize, edges: &[(usize, usize)]) -> (Vec<usize>, Vec<usize>) {\n    let mut in_d = vec![0usize; n];\n    let mut out_d = vec![0usize; n];\n    for &(u, v) in edges { if u < n && v < n { out_d[u] += 1; in_d[v] += 1; } }\n    let sources = (0..n).filter(|&i| in_d[i] == 0).collect();\n    let sinks = (0..n).filter(|&i| out_d[i] == 0).collect();\n    (sources, sinks)\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(graph_sources_and_sinks(4, &[(0,1),(1,2)]), (vec![0,3], vec![2,3])); } }",
        ),
        (
            "Compute the longest path length (in edges) in a DAG of `n` nodes, or `None` if the graph has a cycle.",
            "pub fn dag_longest_path_len(n: usize, edges: &[(usize, usize)]) -> Option<usize>",
            "pub fn dag_longest_path_len(n: usize, edges: &[(usize, usize)]) -> Option<usize> {\n    let mut adj = vec![Vec::new(); n];\n    let mut indeg = vec![0usize; n];\n    for &(u, v) in edges { if u < n && v < n { adj[u].push(v); indeg[v] += 1; } }\n    let mut q: std::collections::VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();\n    let mut dp = vec![0usize; n];\n    let mut seen = 0usize;\n    while let Some(u) = q.pop_front() {\n        seen += 1;\n        for &v in &adj[u] {\n            dp[v] = dp[v].max(dp[u] + 1);\n            indeg[v] -= 1;\n            if indeg[v] == 0 { q.push_back(v); }\n        }\n    }\n    (seen == n).then(|| dp.into_iter().max().unwrap_or(0))\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(dag_longest_path_len(4, &[(0,1),(1,2),(2,3),(0,3)]), Some(3)); assert_eq!(dag_longest_path_len(2, &[(0,1),(1,0)]), None); } }",
        ),
        (
            "Count how many strings in `words: &[&str]` start with each query prefix in `queries: &[&str]` using a prefix trie.",
            "pub fn trie_prefix_counts(words: &[&str], queries: &[&str]) -> Vec<usize>",
            "pub fn trie_prefix_counts(words: &[&str], queries: &[&str]) -> Vec<usize> {\n    use std::collections::HashMap;\n    #[derive(Default)] struct Node { count: usize, next: HashMap<char, usize> }\n    let mut nodes = vec![Node::default()];\n    for &w in words {\n        let mut cur = 0usize;\n        nodes[cur].count += 1;\n        for ch in w.chars() {\n            let nxt = if let Some(&id) = nodes[cur].next.get(&ch) { id } else { let id = nodes.len(); nodes.push(Node::default()); nodes[cur].next.insert(ch, id); id };\n            cur = nxt;\n            nodes[cur].count += 1;\n        }\n    }\n    queries.iter().map(|&q| {\n        let mut cur = 0usize;\n        for ch in q.chars() {\n            let Some(&nxt) = nodes[cur].next.get(&ch) else { return 0; };\n            cur = nxt;\n        }\n        nodes[cur].count\n    }).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(trie_prefix_counts(&[\"apple\",\"app\",\"apricot\",\"bat\"], &[\"app\",\"ap\",\"b\",\"z\"]), vec![2, 3, 1, 0]); } }",
        ),
        (
            "Return the lowest common ancestor (LCA) of nodes `a` and `b` in a rooted tree given by `parent: &[Option<usize>]` (`parent[root] == None`), or `None` if disconnected/out-of-bounds.",
            "pub fn tree_lca_parent_array(parent: &[Option<usize>], a: usize, b: usize) -> Option<usize>",
            "pub fn tree_lca_parent_array(parent: &[Option<usize>], a: usize, b: usize) -> Option<usize> {\n    if a >= parent.len() || b >= parent.len() { return None; }\n    let mut anc = std::collections::HashSet::new();\n    let mut cur = Some(a);\n    while let Some(u) = cur { if !anc.insert(u) { break; } cur = parent[u]; }\n    let mut cur = Some(b);\n    while let Some(u) = cur { if anc.contains(&u) { return Some(u); } cur = parent[u]; }\n    None\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let p = [None, Some(0), Some(0), Some(1), Some(1)]; assert_eq!(tree_lca_parent_array(&p, 3, 4), Some(1)); assert_eq!(tree_lca_parent_array(&p, 3, 2), Some(0)); } }",
        ),
        (
            "Compute the depth of every node in a forest defined by `parent: &[Option<usize>]` (`root` has depth `0`).",
            "pub fn forest_node_depths(parent: &[Option<usize>]) -> Vec<usize>",
            "pub fn forest_node_depths(parent: &[Option<usize>]) -> Vec<usize> {\n    let n = parent.len();\n    let mut depth = vec![usize::MAX; n];\n    for i in 0..n {\n        let mut path = Vec::new();\n        let mut cur = i;\n        while depth[cur] == usize::MAX {\n            path.push(cur);\n            if let Some(p) = parent[cur] { cur = p; } else { break; }\n        }\n        let mut d = if depth[cur] == usize::MAX { 0 } else { depth[cur] + 1 };\n        if depth[cur] == usize::MAX { let root = path.pop().unwrap(); depth[root] = 0; d = 1; }\n        while let Some(node) = path.pop() { depth[node] = d; d += 1; }\n    }\n    depth\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(forest_node_depths(&[None, Some(0), Some(1), Some(0)]), vec![0, 1, 2, 1]); } }",
        ),
        (
            "Merge `k` sorted `Vec<i64>` lists into a single sorted `Vec<i64>` using a min-heap (`BinaryHeap<Reverse<_>>`).",
            "pub fn merge_k_sorted_vecs(lists: &[Vec<i64>]) -> Vec<i64>",
            "pub fn merge_k_sorted_vecs(lists: &[Vec<i64>]) -> Vec<i64> {\n    use std::cmp::Reverse;\n    use std::collections::BinaryHeap;\n    let mut heap = BinaryHeap::new();\n    let total: usize = lists.iter().map(Vec::len).sum();\n    for (li, lst) in lists.iter().enumerate() { if let Some(&v) = lst.first() { heap.push(Reverse((v, li, 0usize))); } }\n    let mut out = Vec::with_capacity(total);\n    while let Some(Reverse((v, li, idx))) = heap.pop() {\n        out.push(v);\n        if idx + 1 < lists[li].len() { heap.push(Reverse((lists[li][idx + 1], li, idx + 1))); }\n    }\n    out\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(merge_k_sorted_vecs(&[vec![1,4,7], vec![2,5], vec![3,6]]), vec![1,2,3,4,5,6,7]); } }",
        ),
        (
            "Return the minimum total cost to connect all sticks in `lengths: &[u64]` where merging two sticks of lengths `a` and `b` costs `a + b` (Huffman / min-heap).",
            "pub fn min_connect_sticks_cost(lengths: &[u64]) -> u64",
            "pub fn min_connect_sticks_cost(lengths: &[u64]) -> u64 {\n    use std::cmp::Reverse;\n    use std::collections::BinaryHeap;\n    let mut heap: BinaryHeap<Reverse<u64>> = lengths.iter().copied().map(Reverse).collect();\n    let mut cost = 0u64;\n    while heap.len() > 1 {\n        let Reverse(a) = heap.pop().unwrap();\n        let Reverse(b) = heap.pop().unwrap();\n        let s = a + b;\n        cost += s;\n        heap.push(Reverse(s));\n    }\n    cost\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(min_connect_sticks_cost(&[2, 4, 3]), 14); assert_eq!(min_connect_sticks_cost(&[5]), 0); } }",
        ),
        (
            "Return the size of the largest connected component in an undirected graph with `n` vertices and `edges` (`0` if `n == 0`).",
            "pub fn largest_component_size(n: usize, edges: &[(usize, usize)]) -> usize",
            "pub fn largest_component_size(n: usize, edges: &[(usize, usize)]) -> usize {\n    if n == 0 { return 0; }\n    let mut parent: Vec<usize> = (0..n).collect();\n    let mut size = vec![1usize; n];\n    fn find(p: &mut [usize], mut x: usize) -> usize { while p[x] != x { p[x] = p[p[x]]; x = p[x]; } x }\n    let mut best = 1usize;\n    for &(u, v) in edges {\n        if u < n && v < n {\n            let (ru, rv) = (find(&mut parent, u), find(&mut parent, v));\n            if ru != rv { parent[rv] = ru; size[ru] += size[rv]; best = best.max(size[ru]); }\n        }\n    }\n    best\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(largest_component_size(6, &[(0,1),(1,2),(2,3),(4,5)]), 4); } }",
        ),
        (
            "Return all leaf nodes (nodes with no children) of a forest given by `parent: &[Option<usize>]` in ascending order.",
            "pub fn forest_leaf_nodes(parent: &[Option<usize>]) -> Vec<usize>",
            "pub fn forest_leaf_nodes(parent: &[Option<usize>]) -> Vec<usize> {\n    let mut has_child = vec![false; parent.len()];\n    for &p in parent { if let Some(u) = p { if u < has_child.len() { has_child[u] = true; } } }\n    (0..parent.len()).filter(|&i| !has_child[i]).collect()\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(forest_leaf_nodes(&[None, Some(0), Some(0), Some(1)]), vec![2, 3]); } }",
        ),
        (
            "Compute subtree sizes for every node in a rooted tree given by `parent: &[Option<usize>]` (every node counts itself plus all descendants).",
            "pub fn tree_subtree_sizes(parent: &[Option<usize>]) -> Vec<usize>",
            "pub fn tree_subtree_sizes(parent: &[Option<usize>]) -> Vec<usize> {\n    let n = parent.len();\n    let mut indeg = vec![0usize; n];\n    for &p in parent { if let Some(u) = p { if u < n { indeg[u] += 1; } } }\n    let mut sz = vec![1usize; n];\n    let mut q: std::collections::VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();\n    while let Some(u) = q.pop_front() {\n        if let Some(p) = parent[u] {\n            if p < n { sz[p] += sz[u]; indeg[p] -= 1; if indeg[p] == 0 { q.push_back(p); } }\n        }\n    }\n    sz\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(tree_subtree_sizes(&[None, Some(0), Some(0), Some(1)]), vec![4, 2, 1, 1]); } }",
        ),
        (
            "Count the number of triangles `(u < v < w)` in an undirected graph with `n` vertices and `edges`.",
            "pub fn count_undirected_triangles(n: usize, edges: &[(usize, usize)]) -> usize",
            "pub fn count_undirected_triangles(n: usize, edges: &[(usize, usize)]) -> usize {\n    let mut adj = vec![std::collections::BTreeSet::new(); n];\n    for &(u, v) in edges { if u < n && v < n && u != v { adj[u].insert(v); adj[v].insert(u); } }\n    let mut tris = 0usize;\n    for u in 0..n {\n        for &v in adj[u].range((u + 1)..n) {\n            for &w in adj[v].range((v + 1)..n) {\n                if adj[u].contains(&w) { tris += 1; }\n            }\n        }\n    }\n    tris\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert_eq!(count_undirected_triangles(4, &[(0,1),(1,2),(2,0),(2,3)]), 1); } }",
        ),
        (
            "Compute all-pairs shortest path matrix (`Option<u64>`) for a small directed weighted graph (`n` nodes) using Floyd-Warshall.",
            "pub fn floyd_warshall_u64(n: usize, edges: &[(usize, usize, u64)]) -> Vec<Vec<Option<u64>>>",
            "pub fn floyd_warshall_u64(n: usize, edges: &[(usize, usize, u64)]) -> Vec<Vec<Option<u64>>> {\n    let mut d = vec![vec![None; n]; n];\n    for i in 0..n { d[i][i] = Some(0); }\n    for &(u, v, w) in edges {\n        if u < n && v < n && d[u][v].is_none_or(|cur| w < cur) { d[u][v] = Some(w); }\n    }\n    for k in 0..n {\n        for i in 0..n {\n            let Some(dik) = d[i][k] else { continue; };\n            for j in 0..n {\n                if let Some(dkj) = d[k][j] {\n                    let cand = dik.saturating_add(dkj);\n                    if d[i][j].is_none_or(|cur| cand < cur) { d[i][j] = Some(cand); }\n                }\n            }\n        }\n    }\n    d\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { let d = floyd_warshall_u64(3, &[(0,1,4),(1,2,2),(0,2,10)]); assert_eq!(d[0][2], Some(6)); } }",
        ),
        (
            "Return `true` iff every node in a directed graph of `n` nodes is reachable from `0` and can reach `0` (strongly connected).",
            "pub fn is_strongly_connected(n: usize, edges: &[(usize, usize)]) -> bool",
            "pub fn is_strongly_connected(n: usize, edges: &[(usize, usize)]) -> bool {\n    if n <= 1 { return true; }\n    let reach = |rev: bool| -> usize {\n        let mut adj = vec![Vec::new(); n];\n        for &(u, v) in edges { if u < n && v < n { if rev { adj[v].push(u); } else { adj[u].push(v); } } }\n        let mut vis = vec![false; n];\n        let mut st = vec![0usize]; vis[0] = true;\n        let mut c = 0;\n        while let Some(u) = st.pop() { c += 1; for &v in &adj[u] { if !vis[v] { vis[v] = true; st.push(v); } } }\n        c\n    };\n    reach(false) == n && reach(true) == n\n}",
            "#[cfg(test)] mod tests { use super::*; #[test] fn ok() { assert!(is_strongly_connected(3, &[(0,1),(1,2),(2,0)])); assert!(!is_strongly_connected(3, &[(0,1),(1,2)])); } }",
        ),
    ];
    for &(prompt, sig, code, tests) in core {
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            prompt,
            sig,
            code,
            tests,
        ));
        seq += 1;
    }

    // 2. Parametric hop/degree/k-hop/budget graph queries (56 tasks: 14 patterns x 4 parameters)
    for k in [1usize, 2, 3, 4] {
        let fn_hop = format!("nodes_within_{k}_hops");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return all sorted node IDs reachable from `src` in at most `{k}` directed edges (`edges` on `0..n`)."),
            format!("pub fn {fn_hop}(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<usize>"),
            format!("pub fn {fn_hop}(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<usize> {{\n    if src >= n {{ return Vec::new(); }}\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v) in edges {{ if u < n && v < n {{ adj[u].push(v); }} }}\n    let mut dist = vec![usize::MAX; n];\n    let mut q = std::collections::VecDeque::new();\n    dist[src] = 0; q.push_back(src);\n    while let Some(u) = q.pop_front() {{\n        if dist[u] == {k} {{ continue; }}\n        for &v in &adj[u] {{ if dist[v] == usize::MAX {{ dist[v] = dist[u] + 1; q.push_back(v); }} }}\n    }}\n    (0..n).filter(|&i| dist[i] <= {k}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (0..6).map(|i| (i, i+1)).collect(); assert_eq!({fn_hop}(7, &es, 0).len(), {k} + 1); }} }}"),
        ));
        seq += 1;

        let fn_deg = format!("nodes_with_outdeg_ge_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return sorted node IDs in `0..n` whose out-degree in `edges` is `>= {k}`."),
            format!("pub fn {fn_deg}(n: usize, edges: &[(usize, usize)]) -> Vec<usize>"),
            format!("pub fn {fn_deg}(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {{\n    let mut d = vec![0usize; n];\n    for &(u, v) in edges {{ if u < n && v < n {{ d[u] += 1; }} }}\n    (0..n).filter(|&i| d[i] >= {k}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (1..=({k})).map(|v| (0, v)).collect(); assert_eq!({fn_deg}({k} + 2, &es), vec![0]); }} }}"),
        ));
        seq += 1;

        let fn_ind = format!("nodes_with_indeg_eq_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return sorted node IDs in `0..n` whose in-degree in `edges` is exactly `{k}`."),
            format!("pub fn {fn_ind}(n: usize, edges: &[(usize, usize)]) -> Vec<usize>"),
            format!("pub fn {fn_ind}(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {{\n    let mut d = vec![0usize; n];\n    for &(u, v) in edges {{ if u < n && v < n {{ d[v] += 1; }} }}\n    (0..n).filter(|&i| d[i] == {k}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (1..=({k})).map(|u| (u, 0)).collect(); assert_eq!({fn_ind}({k} + 2, &es), vec![0]); }} }}"),
        ));
        seq += 1;

        let fn_ex = format!("nodes_at_exact_depth_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return sorted node IDs at exact BFS distance `{k}` from `src` in an undirected graph on `0..n`."),
            format!("pub fn {fn_ex}(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<usize>"),
            format!("pub fn {fn_ex}(n: usize, edges: &[(usize, usize)], src: usize) -> Vec<usize> {{\n    if src >= n {{ return Vec::new(); }}\n    let mut adj = vec![Vec::new(); n];\n    for &(u, v) in edges {{ if u < n && v < n {{ adj[u].push(v); adj[v].push(u); }} }}\n    let mut dist = vec![usize::MAX; n];\n    let mut q = std::collections::VecDeque::new();\n    dist[src] = 0; q.push_back(src);\n    while let Some(u) = q.pop_front() {{\n        if dist[u] == {k} {{ continue; }}\n        for &v in &adj[u] {{ if dist[v] == usize::MAX {{ dist[v] = dist[u] + 1; q.push_back(v); }} }}\n    }}\n    (0..n).filter(|&i| dist[i] == {k}).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (0..6).map(|i| (i, i+1)).collect(); assert_eq!({fn_ex}(7, &es, 0), vec![{k}]); }} }}"),
        ));
        seq += 1;

        let fn_w = format!("filter_edges_weight_le_{k}0");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Count connected components of `n` nodes using only undirected edges with weight `<= {k}0`."),
            format!("pub fn {fn_w}(n: usize, edges: &[(usize, usize, u64)]) -> usize"),
            format!("pub fn {fn_w}(n: usize, edges: &[(usize, usize, u64)]) -> usize {{\n    let mut p: Vec<usize> = (0..n).collect();\n    fn find(p: &mut [usize], mut x: usize) -> usize {{ while p[x] != x {{ p[x] = p[p[x]]; x = p[x]; }} x }}\n    let mut comps = n;\n    for &(u, v, w) in edges {{\n        if u < n && v < n && w <= {k}0 {{\n            let (a, b) = (find(&mut p, u), find(&mut p, v));\n            if a != b {{ p[a] = b; comps -= 1; }}\n        }}\n    }}\n    comps\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_w}(3, &[(0,1,{k}0), (1,2,{k}0 + 1)]), 2); }} }}"),
        ));
        seq += 1;

        let fn_top = format!("top_{k}_outdegree_nodes");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return up to `{k}` nodes with the highest out-degree in a directed graph (tie-break by smaller node ID)."),
            format!("pub fn {fn_top}(n: usize, edges: &[(usize, usize)]) -> Vec<usize>"),
            format!("pub fn {fn_top}(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {{\n    let mut d = vec![0usize; n];\n    for &(u, v) in edges {{ if u < n && v < n {{ d[u] += 1; }} }}\n    let mut nodes: Vec<usize> = (0..n).collect();\n    nodes.sort_by(|&a, &b| d[b].cmp(&d[a]).then_with(|| a.cmp(&b)));\n    nodes.truncate({k});\n    nodes\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let r = {fn_top}(5, &[(2,0),(2,1),(2,3)]); assert_eq!(r[0], 2); assert_eq!(r.len(), {k}); }} }}"),
        ));
        seq += 1;

        let fn_rev = format!("reverse_reach_within_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Count how many nodes can reach `target` in at most `{k}` directed edges (including `target` if `< n`)."),
            format!("pub fn {fn_rev}(n: usize, edges: &[(usize, usize)], target: usize) -> usize"),
            format!("pub fn {fn_rev}(n: usize, edges: &[(usize, usize)], target: usize) -> usize {{\n    if target >= n {{ return 0; }}\n    let mut radj = vec![Vec::new(); n];\n    for &(u, v) in edges {{ if u < n && v < n {{ radj[v].push(u); }} }}\n    let mut dist = vec![usize::MAX; n];\n    let mut q = std::collections::VecDeque::new();\n    dist[target] = 0; q.push_back(target);\n    while let Some(u) = q.pop_front() {{\n        if dist[u] == {k} {{ continue; }}\n        for &v in &radj[u] {{ if dist[v] == usize::MAX {{ dist[v] = dist[u] + 1; q.push_back(v); }} }}\n    }}\n    dist.into_iter().filter(|&d| d <= {k}).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (0..5).map(|i| (i, i+1)).collect(); assert_eq!({fn_rev}(6, &es, 5), {k} + 1); }} }}"),
        ));
        seq += 1;

        let fn_core = format!("k_core_nodes_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return sorted node IDs belonging to the `{k}`-core of an undirected simple graph (maximal subgraph where every node has degree `>= {k}`)."),
            format!("pub fn {fn_core}(n: usize, edges: &[(usize, usize)]) -> Vec<usize>"),
            format!("pub fn {fn_core}(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {{\n    let mut adj = vec![std::collections::BTreeSet::new(); n];\n    for &(u, v) in edges {{ if u < n && v < n && u != v {{ adj[u].insert(v); adj[v].insert(u); }} }}\n    let mut deg: Vec<usize> = adj.iter().map(|s| s.len()).collect();\n    let mut removed = vec![false; n];\n    let mut q: std::collections::VecDeque<usize> = (0..n).filter(|&i| deg[i] < {k}).collect();\n    for &u in &q {{ removed[u] = true; }}\n    while let Some(u) = q.pop_front() {{\n        for &v in &adj[u] {{\n            if !removed[v] {{\n                deg[v] -= 1;\n                if deg[v] < {k} {{ removed[v] = true; q.push_back(v); }}\n            }}\n        }}\n    }}\n    (0..n).filter(|&i| !removed[i]).collect()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut es = Vec::new(); for i in 0..({k} + 1) {{ for j in (i+1)..({k} + 1) {{ es.push((i, j)); }} }} assert_eq!({fn_core}({k} + 2, &es).len(), {k} + 1); }} }}"),
        ));
        seq += 1;

        let fn_he = format!("heavy_edges_sum_ge_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Sum weights of all directed edges `(u, v, w)` whose weight is `>= {k}`."),
            format!("pub fn {fn_he}(edges: &[(usize, usize, u64)]) -> u64"),
            format!("pub fn {fn_he}(edges: &[(usize, usize, u64)]) -> u64 {{\n    edges.iter().filter(|&&(_, _, w)| w >= {k} as u64).map(|&(_, _, w)| w).sum()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_he}(&[(0,1,{k} as u64), (1,2,0)]), {k} as u64); }} }}"),
        ));
        seq += 1;

        let fn_anc = format!("kth_ancestor_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Return the `{k}`-th ancestor of `node` in `parent: &[Option<usize>]`, or `None` if `node` is out of bounds or does not have `{k}` ancestors."),
            format!("pub fn {fn_anc}(parent: &[Option<usize>], mut node: usize) -> Option<usize>"),
            format!("pub fn {fn_anc}(parent: &[Option<usize>], mut node: usize) -> Option<usize> {{\n    if node >= parent.len() {{ return None; }}\n    for _ in 0..{k} {{ node = parent[node]?; if node >= parent.len() {{ return None; }} }}\n    Some(node)\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut p = vec![None]; for i in 1..=({k} + 1) {{ p.push(Some(i - 1)); }} assert_eq!({fn_anc}(&p, {k}), Some(0)); assert_eq!({fn_anc}(&p, 0), None); }} }}"),
        ));
        seq += 1;

        let fn_comp = format!("components_size_ge_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Count undirected connected components in `0..n` that contain at least `{k}` vertices."),
            format!("pub fn {fn_comp}(n: usize, edges: &[(usize, usize)]) -> usize"),
            format!("pub fn {fn_comp}(n: usize, edges: &[(usize, usize)]) -> usize {{\n    let mut p: Vec<usize> = (0..n).collect();\n    let mut sz = vec![1usize; n];\n    fn find(p: &mut [usize], mut x: usize) -> usize {{ while p[x] != x {{ p[x] = p[p[x]]; x = p[x]; }} x }}\n    for &(u, v) in edges {{ if u < n && v < n {{ let (a, b) = (find(&mut p, u), find(&mut p, v)); if a != b {{ p[b] = a; sz[a] += sz[b]; }} }} }}\n    (0..n).filter(|&i| p[i] == i && sz[i] >= {k}).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let es: Vec<(usize,usize)> = (0..{k}).map(|i| (i, i + 1)).collect(); assert!( {fn_comp}({k} + 1, &es) == 1 ); }} }}"),
        ));
        seq += 1;

        let fn_self = format!("count_self_loops_lt_{k}0");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Count self-loop edges `(u, u)` where `u < {k}0`."),
            format!("pub fn {fn_self}(edges: &[(usize, usize)]) -> usize"),
            format!("pub fn {fn_self}(edges: &[(usize, usize)]) -> usize {{\n    edges.iter().filter(|&&(u, v)| u == v && u < {k}0).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ assert_eq!({fn_self}(&[(0,0),(1,2),({k}0,{k}0)]), 1); }} }}"),
        ));
        seq += 1;

        let fn_heap = format!("kth_largest_stream_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Maintain the `{k}`-th largest `i64` as elements of `stream` arrive using a size-`{k}` min-heap, returning `Option<i64>` after each element."),
            format!("pub fn {fn_heap}(stream: &[i64]) -> Vec<Option<i64>>"),
            format!("pub fn {fn_heap}(stream: &[i64]) -> Vec<Option<i64>> {{\n    use std::cmp::Reverse;\n    use std::collections::BinaryHeap;\n    let mut heap = BinaryHeap::new();\n    let mut out = Vec::with_capacity(stream.len());\n    for &x in stream {{\n        heap.push(Reverse(x));\n        if heap.len() > {k} {{ heap.pop(); }}\n        out.push(if heap.len() == {k} {{ Some(heap.peek().unwrap().0) }} else {{ None }});\n    }}\n    out\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let v: Vec<i64> = (1..=({k} as i64 + 1)).collect(); let r = {fn_heap}(&v); assert_eq!(*r.last().unwrap(), Some(2)); }} }}"),
        ));
        seq += 1;

        let fn_br = format!("count_children_ge_{k}");
        out.push(cand(
            format!("rv113_grp_{seq:03}"),
            "v113_graphs_trees",
            format!("Count nodes in a forest `parent: &[Option<usize>]` that have at least `{k}` direct children."),
            format!("pub fn {fn_br}(parent: &[Option<usize>]) -> usize"),
            format!("pub fn {fn_br}(parent: &[Option<usize>]) -> usize {{\n    let mut ch = vec![0usize; parent.len()];\n    for &p in parent {{ if let Some(u) = p {{ if u < ch.len() {{ ch[u] += 1; }} }} }}\n    ch.into_iter().filter(|&c| c >= {k}).count()\n}}"),
            format!("#[cfg(test)] mod tests {{ use super::*; #[test] fn ok() {{ let mut p = vec![None]; for _ in 0..{k} {{ p.push(Some(0)); }} assert_eq!({fn_br}(&p), 1); }} }}"),
        ));
        seq += 1;
    }

    assert_eq!(out.len(), 80);
    out
}
