pub mod node;
pub mod pool;

use node::NodeId;
use pool::NodePool;

#[derive(Debug)]
pub struct BplusTree<K, V> {
    pool: NodePool<K, V>,
    root: Option<NodeId>,
    k: usize,
}

enum InsertResult<K> {
    AlreadyExists,
    InsertCompleted,
    Split(K, NodeId),
}

enum DeleteResult {
    NoExists,
    DeleteCompleted,
    Underflow,
}

impl<K: Ord + Clone, V: Clone> BplusTree<K, V> {
    pub fn new(degree: usize) -> Self {
        assert!(degree > 0);
        Self {
            pool: NodePool::new(),
            root: None,
            k: degree,
        }
    }

    pub fn search(&self, key: &K) -> Option<&V> {
        let mut now = self.root?;
        loop {
            let node = self.pool.get(now);
            let bin_res = node.keys().binary_search(key);
            if node.is_leaf() {
                return match bin_res {
                    Ok(i) => Some(&node.values()[i]),
                    Err(_) => None,
                };
            }

            now = node.children()[match bin_res {
                Ok(i) => i + 1,
                Err(i) => i,
            }]
        }
    }

    pub fn insert(&mut self, key: K, value: V) -> bool {
        if let None = self.root {
            let (root_id, root) = self.pool.alloc_leaf();
            *root.keys_mut() = vec![key];
            *root.values_mut() = vec![value];
            self.root = Some(root_id);
            return true;
        }

        let root = self.root.unwrap();
        match self.insert_inner(root, key, value) {
            InsertResult::AlreadyExists => false,
            InsertResult::InsertCompleted => true,
            InsertResult::Split(new_key, new_id) => {
                let (new_root_id, new_root) = self.pool.alloc_internal();
                *new_root.children_mut() = vec![root, new_id];
                *new_root.keys_mut() = vec![new_key];
                self.root = Some(new_root_id);
                true
            }
        }
    }

    // seg木のようにするなら，索引の変更を毎回しないといけないが，ここでは必要ない
    // underflowで兄弟から借りる時にkey変更が起きる（これは，親のみに影響）
    pub fn delete(&mut self, key: K) -> bool {
        if let None = self.root {
            return false;
        }

        let root = self.root.unwrap();
        match self.delete_inner(root, key) {
            DeleteResult::DeleteCompleted => true,
            DeleteResult::NoExists => false,
            DeleteResult::Underflow => {
                assert_eq!(self.pool.get(root).keys().len(), 0);

                self.root = if self.pool.get(root).is_leaf() {
                    None
                } else {
                    Some(self.pool.get(root).children()[0])
                };
                self.pool.free(root);
                true
            }
        }
    }

    fn insert_inner(&mut self, now: NodeId, key: K, value: V) -> InsertResult<K> {
        let (idx, next_id) = {
            let node = self.pool.get(now);
            let idx = match node.keys().binary_search(&key) {
                Ok(i) => {
                    if node.is_leaf() {
                        return InsertResult::AlreadyExists;
                    }
                    i + 1
                }
                Err(i) => i,
            };

            let next_id = if node.is_leaf() {
                None
            } else {
                Some(node.children()[idx])
            };

            (idx, next_id)
        };

        if let Some(next) = next_id {
            match self.insert_inner(next, key, value) {
                InsertResult::AlreadyExists => InsertResult::AlreadyExists,
                InsertResult::InsertCompleted => InsertResult::InsertCompleted,
                InsertResult::Split(new_key, new_id) => {
                    let node = self.pool.get_mut(now);
                    node.keys_mut().insert(idx, new_key);
                    node.children_mut().insert(idx + 1, new_id);
                    if self.is_over(now) {
                        let (parent_key, new_id) = self.split(now);
                        InsertResult::Split(parent_key, new_id)
                    } else {
                        InsertResult::InsertCompleted
                    }
                }
            }
        } else {
            let node = self.pool.get_mut(now);
            node.keys_mut().insert(idx, key);
            node.values_mut().insert(idx, value);

            if self.is_over(now) {
                let (parent_key, new_id) = self.split(now);
                InsertResult::Split(parent_key, new_id)
            } else {
                InsertResult::InsertCompleted
            }
        }
    }

    fn delete_inner(&mut self, now: NodeId, key: K) -> DeleteResult {
        let (idx, next_id) = {
            let node = self.pool.get(now);
            let idx = match self.pool.get(now).keys().binary_search(&key) {
                Ok(i) => {
                    if self.pool.get(now).is_leaf() {
                        i
                    } else {
                        i + 1
                    }
                }
                Err(i) => {
                    if self.pool.get(now).is_leaf() {
                        return DeleteResult::NoExists;
                    }
                    i
                }
            };

            let next_id = if node.is_leaf() {
                None
            } else {
                Some(node.children()[idx])
            };

            (idx, next_id)
        };

        if let Some(next) = next_id {
            match self.delete_inner(next, key) {
                DeleteResult::DeleteCompleted => DeleteResult::DeleteCompleted,
                DeleteResult::NoExists => DeleteResult::NoExists,
                DeleteResult::Underflow => {
                    let merge_idx = if idx < self.pool.get(now).keys().len() {
                        idx
                    } else {
                        idx - 1
                    };
                    self.merge(now, merge_idx);
                    let merged_child_id = self.pool.get(now).children()[merge_idx];

                    if self.is_over(merged_child_id) {
                        let (new_key, new_id) = self.split(merged_child_id);
                        let node = self.pool.get_mut(now);
                        node.keys_mut().insert(merge_idx, new_key);
                        node.children_mut().insert(merge_idx + 1, new_id);
                    }

                    if self.is_under(now) {
                        DeleteResult::Underflow
                    } else {
                        DeleteResult::DeleteCompleted
                    }
                }
            }
        } else {
            let node = self.pool.get_mut(now);
            node.keys_mut().remove(idx);
            node.values_mut().remove(idx);
            if self.is_under(now) {
                DeleteResult::Underflow
            } else {
                DeleteResult::DeleteCompleted
            }
        }
    }

    /**
     * keyを，
     * 葉 -> 最大2k-1個
     * 内部-> 最大2k個
     */
    fn is_over(&self, id: NodeId) -> bool {
        let node = self.pool.get(id);
        node.keys().len() >= 2 * self.k + (!node.is_leaf() as usize)
    }

    fn is_under(&self, id: NodeId) -> bool {
        let node = self.pool.get(id);
        node.keys().len()
            < if self.root == Some(id) {
                1
            } else {
                self.k
            }
    }

    fn split(&mut self, old_id: NodeId) -> (K, NodeId) {
        let is_leaf = self.pool.get(old_id).is_leaf();
        
        if is_leaf {
            // Leaf nodeの分割
            let (new_keys, new_values, new_next) = {
                let old_leaf = self.pool.get_mut(old_id);
                let siz = old_leaf.keys().len();
                (
                    old_leaf.keys_mut().split_off(siz / 2),
                    old_leaf.values_mut().split_off(siz / 2),
                    *old_leaf.next(),
                )
            };

            let (new_leaf_id, new_leaf) = self.pool.alloc_leaf();
            *new_leaf.keys_mut() = new_keys;
            *new_leaf.values_mut() = new_values;
            *new_leaf.next_mut() = new_next;
            *new_leaf.prev_mut() = Some(old_id);
            let parent_key = new_leaf.keys()[0].clone();
            if let Some(id) = new_next {
                *self.pool.get_mut(id).prev_mut() = Some(new_leaf_id);
            }
            *self.pool.get_mut(old_id).next_mut() = Some(new_leaf_id);

            (parent_key, new_leaf_id)
        } else {
            // Internal nodeの分割
            let (new_keys, new_children, parent_key) = {
                let old_node = self.pool.get_mut(old_id);
                let siz = old_node.keys().len();
                let new_keys = old_node.keys_mut().split_off((siz + 1) / 2);
                let parent_key = old_node.keys_mut().pop().unwrap();
                let new_children = old_node.children_mut().split_off((siz + 1) / 2);
                (new_keys, new_children, parent_key)
            };

            let (new_internal_id, new_internal) = self.pool.alloc_internal();
            *new_internal.keys_mut() = new_keys;
            *new_internal.children_mut() = new_children;

            (parent_key, new_internal_id)
        }
    }

    fn merge(&mut self, now: NodeId, idx: usize) {
        // now Nodeの(idx, idx + 1)を結合させる．一つ下がleafかどうかで挙動が変わる
        let (left_id, right_id) = {
            let now_node = self.pool.get(now);
            (now_node.children()[idx], now_node.children()[idx + 1])
        };

        let is_leaf = self.pool.get(right_id).is_leaf();

        if is_leaf {
            // Leaf nodeのマージ
            let (right_keys, right_values, right_next) = {
                let right_node = self.pool.get_mut(right_id);
                (
                    std::mem::take(right_node.keys_mut()),
                    std::mem::take(right_node.values_mut()),
                    *right_node.next(),
                )
            };

            // Vec::extendでは，引数はmoveされる
            let left_node = self.pool.get_mut(left_id);
            left_node.keys_mut().extend(right_keys);
            left_node.values_mut().extend(right_values);
            *left_node.next_mut() = right_next;

            if let Some(next_id) = right_next {
                *self.pool.get_mut(next_id).prev_mut() = Some(left_id);
            }

            let now_node = self.pool.get_mut(now);
            now_node.keys_mut().remove(idx);
            now_node.children_mut().remove(idx + 1);
        } else {
            let mid_key = self.pool.get_mut(now).keys_mut().remove(idx);

            let (right_keys, right_children) = {
                let right_node = self.pool.get_mut(right_id);
                (
                    std::mem::take(right_node.keys_mut()),
                    std::mem::take(right_node.children_mut()),
                )
            };

            let left_node = self.pool.get_mut(left_id);
            left_node.keys_mut().push(mid_key);
            left_node.keys_mut().extend(right_keys);
            left_node.children_mut().extend(right_children);

            // 親ノードから子を削除
            self.pool.get_mut(now).children_mut().remove(idx + 1);
        }

        self.pool.free(right_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Debug;
    use std::time::Instant;

    fn assert_keys_sorted<K: Ord + Debug>(keys: &[K]) {
        for i in 1..keys.len() {
            assert!(keys[i - 1] < keys[i], "keys not sorted");
        }
    }

    fn assert_leaf_links<K: Ord + Debug, V: Clone>(tree: &BplusTree<K, V>) {
        let Some(mut current) = tree.root else {
            return;
        };

        let leftmost_leaf = loop {
            let node = tree.pool.get(current);
            if node.is_leaf() {
                break current;
            }
            current = node.children()[0];
        };

        let mut prev: Option<NodeId> = None;
        let mut current_leaf = Some(leftmost_leaf);
        let mut last_key: Option<&K> = None;

        while let Some(leaf_id) = current_leaf {
            let leaf = tree.pool.get(leaf_id);
            let values = leaf.values();

            assert_eq!(
                values.len(),
                leaf.keys().len(),
                "leaf values/keys length mismatch"
            );
            assert_keys_sorted(leaf.keys());

            if let Some(prev_id) = prev {
                assert_eq!(*leaf.prev(), Some(prev_id), "prev link mismatch");
            } else {
                assert_eq!(*leaf.prev(), None, "leftmost leaf has prev");
            }

            if let Some(last) = last_key {
                if let Some(first) = leaf.keys().first() {
                    assert!(last <= first, "leaf chain not sorted");
                }
            }

            last_key = leaf.keys().last();
            prev = Some(leaf_id);
            current_leaf = *leaf.next();
        }
    }

    fn assert_node_invariants<K: Ord + Clone + Debug, V: Clone>(
        tree: &BplusTree<K, V>,
        node_id: NodeId,
        min_key: Option<K>,
        max_key: Option<K>,
    ) -> (K, K) {
        let node = tree.pool.get(node_id);
        assert_keys_sorted(node.keys());

        if node.is_leaf() {
            let values = node.values();
            assert_eq!(
                values.len(),
                node.keys().len(),
                "leaf values/keys length mismatch"
            );
            if let Some(min) = min_key.as_ref() {
                for key in node.keys() {
                    assert!(key >= min, "leaf key below min bound");
                }
            }
            if let Some(max) = max_key.as_ref() {
                for key in node.keys() {
                    assert!(key < max, "leaf key above max bound");
                }
            }

            let first = node.keys().first().unwrap().clone();
            let last = node.keys().last().unwrap().clone();
            (first, last)
        } else {
            let children = node.children();
            assert_eq!(
                children.len(),
                node.keys().len() + 1,
                "children/keys count mismatch"
            );

            let mut child_mins = Vec::with_capacity(children.len());
            let mut child_maxs = Vec::with_capacity(children.len());

            for (i, &child_id) in children.iter().enumerate() {
                let lower = if i == 0 {
                    min_key.clone()
                } else {
                    Some(node.keys()[i - 1].clone())
                };
                let upper = if i == node.keys().len() {
                    max_key.clone()
                } else {
                    Some(node.keys()[i].clone())
                };
                let (cmin, cmax) = assert_node_invariants(tree, child_id, lower, upper);
                child_mins.push(cmin);
                child_maxs.push(cmax);
            }

            for i in 0..node.keys().len() {
                // 内部ノードのキーは分離キーとして機能すれば良い
                // keys[i]は左の子の最大値以上、右の子の最小値以下であるべき
                assert!(
                    child_maxs[i] <= node.keys()[i],
                    "internal key too small: key={:?}, left_max={:?}",
                    node.keys()[i],
                    child_maxs[i]
                );
                assert!(
                    node.keys()[i] <= child_mins[i + 1],
                    "internal key too large: key={:?}, right_min={:?}",
                    node.keys()[i],
                    child_mins[i + 1]
                );
            }

            (
                child_mins.first().unwrap().clone(),
                child_maxs.last().unwrap().clone(),
            )
        }
    }

    fn assert_bplus_invariants<K: Ord + Clone + Debug, V: Clone>(tree: &BplusTree<K, V>) {
        let Some(root) = tree.root else {
            return;
        };

        let root_node = tree.pool.get(root);
        if !root_node.is_leaf() {
            assert!(
                root_node.children().len() >= 2,
                "root internal node has too few children"
            );
        }

        let _ = assert_node_invariants(tree, root, None, None);
        assert_leaf_links(tree);
    }

    #[test]
    fn test_insert_single_element() {
        let mut tree = BplusTree::new(2);
        assert!(tree.insert(10, "ten".to_string()));
        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
    }

    #[test]
    fn test_insert_duplicate() {
        let mut tree = BplusTree::new(2);
        assert!(tree.insert(10, "ten".to_string()));
        assert!(tree.insert(20, "twenty".to_string()));
        assert!(tree.insert(30, "thirty".to_string()));
        assert!(tree.insert(40, "forty".to_string()));
        assert!(tree.insert(50, "fifty".to_string()));
        assert!(!tree.insert(10, "ten_again".to_string()));
        assert!(!tree.insert(20, "twenty_again".to_string()));
        assert!(!tree.insert(30, "thirty_again".to_string()));
        assert!(!tree.insert(40, "forty_again".to_string()));
        assert!(!tree.insert(50, "fifty_again".to_string()));
    }

    #[test]
    fn test_insert_duplicate_medium() {
        use rand::seq::SliceRandom;
        use rand::thread_rng;

        let mut tree = BplusTree::new(2);
        let mut pairs: Vec<(i32, String)> = (1..=20).map(|i| (i, format!("value_{i}"))).collect();
        let mut rng = thread_rng();
        pairs.shuffle(&mut rng);

        for (k, v) in &pairs {
            assert!(tree.insert(k, v));
        }
        for (k, v) in &pairs {
            assert!(!tree.insert(k, v));
        }
    }

    #[test]
    fn test_insert_multiple_no_split() {
        let mut tree = BplusTree::new(3);
        assert!(tree.insert(10, "ten".to_string()));
        assert!(tree.insert(20, "twenty".to_string()));
        assert!(tree.insert(5, "five".to_string()));

        assert_eq!(tree.search(&5), Some(&"five".to_string()));
        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
        assert_eq!(tree.search(&20), Some(&"twenty".to_string()));
        assert_eq!(tree.search(&15), None);
    }

    #[test]
    fn test_insert_with_leaf_split() {
        let mut tree = BplusTree::new(2);
        assert!(tree.insert(10, "ten".to_string()));
        assert!(tree.insert(20, "twenty".to_string()));
        assert!(tree.insert(30, "thirty".to_string()));
        assert!(tree.insert(40, "forty".to_string()));
        assert!(tree.insert(50, "fifty".to_string()));

        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
        assert_eq!(tree.search(&20), Some(&"twenty".to_string()));
        assert_eq!(tree.search(&30), Some(&"thirty".to_string()));
        assert_eq!(tree.search(&40), Some(&"forty".to_string()));
        assert_eq!(tree.search(&50), Some(&"fifty".to_string()));
    }

    #[test]
    fn test_insert_descending_order() {
        let mut tree = BplusTree::new(2);
        assert!(tree.insert(50, "fifty".to_string()));
        assert!(tree.insert(40, "forty".to_string()));
        assert!(tree.insert(30, "thirty".to_string()));
        assert!(tree.insert(20, "twenty".to_string()));
        assert!(tree.insert(10, "ten".to_string()));

        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
        assert_eq!(tree.search(&20), Some(&"twenty".to_string()));
        assert_eq!(tree.search(&30), Some(&"thirty".to_string()));
        assert_eq!(tree.search(&40), Some(&"forty".to_string()));
        assert_eq!(tree.search(&50), Some(&"fifty".to_string()));
    }

    #[test]
    fn test_insert_many_elements() {
        let mut tree = BplusTree::new(3);

        // 1から20まで挿入
        for i in 1..=20 {
            assert!(tree.insert(i, format!("value_{}", i)));
        }

        // すべて検索できることを確認
        for i in 1..=20 {
            assert_eq!(tree.search(&i), Some(&format!("value_{}", i)));
        }

        // 存在しないキーは見つからない
        assert_eq!(tree.search(&0), None);
        assert_eq!(tree.search(&21), None);
    }

    #[test]
    fn test_leaf_links_after_multiple_splits() {
        let mut tree = BplusTree::new(2);

        // 大量の要素を挿入して複数回のスプリットを発生させる
        for i in 1..=30 {
            tree.insert(i, format!("value_{}", i));
        }

        // 最も左の葉を見つける
        let mut current = tree.root.unwrap();
        let leftmost_leaf = loop {
            let node = tree.pool.get(current);
            if node.is_leaf() {
                break current;
            }
            current = node.children()[0];
        };

        // 葉ノードのチェーンが途切れていないことを確認
        let mut leaf_count = 0;
        let mut collected_keys = Vec::new();
        let mut collected_values = Vec::new();
        let mut current_leaf = Some(leftmost_leaf);

        while let Some(leaf_id) = current_leaf {
            leaf_count += 1;
            let leaf = tree.pool.get(leaf_id);
            collected_keys.extend(leaf.keys().clone());
            collected_values.extend(leaf.values().clone());

            // prev と next の一貫性をチェック
            if let Some(next_id) = *leaf.next() {
                let next_leaf = tree.pool.get(next_id);
                assert_eq!(*next_leaf.prev(), Some(leaf_id));
            }

            current_leaf = *leaf.next();
        }

        // すべてのキーとバリューが含まれていることを確認
        assert_eq!(collected_keys, (1..=30).collect::<Vec<_>>());
        assert_eq!(
            collected_values,
            (1..=30).map(|i| format!("value_{}", i)).collect::<Vec<_>>()
        );
        assert!(leaf_count > 1); // 複数の葉ノードが存在することを確認
    }

    #[test]
    fn test_leaf_links_descending_insertion() {
        let mut tree = BplusTree::new(3);

        // 降順で挿入
        for i in (1..=15).rev() {
            tree.insert(i, format!("value_{}", i));
        }

        // 最も左の葉を見つける
        let mut current = tree.root.unwrap();
        let leftmost_leaf = loop {
            let node = tree.pool.get(current);
            if node.is_leaf() {
                break current;
            }
            current = node.children()[0];
        };

        // next を辿ってキーとバリューを収集
        let mut keys = Vec::new();
        let mut values = Vec::new();
        let mut current_leaf = Some(leftmost_leaf);

        while let Some(leaf_id) = current_leaf {
            let leaf = tree.pool.get(leaf_id);
            keys.extend(leaf.keys().clone());
            values.extend(leaf.values().clone());
            current_leaf = *leaf.next();
        }

        // 降順で挿入しても、葉ノードは昇順に保たれる
        assert_eq!(keys, (1..=15).collect::<Vec<_>>());
        assert_eq!(
            values,
            (1..=15).map(|i| format!("value_{}", i)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_invariants_each_insert() {
        let mut tree = BplusTree::new(3);

        for i in 1..=200 {
            assert!(tree.insert(i, format!("value_{}", i)));
            assert_bplus_invariants(&tree);
        }
    }

    #[test]
    #[ignore]
    fn test_insert_large_time_limit_deg_4() {
        let mut tree = BplusTree::new(4);
        let n = 200000;
        let start = Instant::now();

        for i in 1..=n {
            tree.insert(i, format!("value_{}", i));
        }

        let elapsed = start.elapsed();
        assert!(
            elapsed.as_secs_f64() <= 1.0,
            "insert took too long: {:?}",
            elapsed
        );
        assert_bplus_invariants(&tree);
    }

    #[test]
    #[ignore]
    fn test_insert_large_time_limit_deg_20() {
        let mut tree = BplusTree::new(20);
        let n = 200000;
        let start = Instant::now();

        for i in 1..=n {
            tree.insert(i, format!("value_{}", i));
        }

        let elapsed = start.elapsed();
        assert!(
            elapsed.as_secs_f64() <= 1.0,
            "insert took too long: {:?}",
            elapsed
        );
        assert_bplus_invariants(&tree);
    }

    #[test]
    #[ignore]
    fn test_insert_large_time_limit_deg_100() {
        let mut tree = BplusTree::new(100);
        let n = 200000;
        let start = Instant::now();

        for i in 1..=n {
            tree.insert(i, format!("value_{}", i));
        }

        let elapsed = start.elapsed();
        assert!(
            elapsed.as_secs_f64() <= 1.0,
            "insert took too long: {:?}",
            elapsed
        );
        assert_bplus_invariants(&tree);
    }

    // ============= Delete テスト =============

    #[test]
    fn test_delete_single_element() {
        let mut tree = BplusTree::new(2);
        tree.insert(10, "ten".to_string());
        
        assert!(tree.delete(10));
        assert_eq!(tree.search(&10), None);
        assert_eq!(tree.root, None);
    }

    #[test]
    fn test_delete_nonexistent() {
        let mut tree = BplusTree::new(2);
        tree.insert(10, "ten".to_string());
        tree.insert(20, "twenty".to_string());
        
        assert!(!tree.delete(15));
        assert!(!tree.delete(5));
        assert!(!tree.delete(30));
        
        // 既存の要素はまだ存在する
        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
        assert_eq!(tree.search(&20), Some(&"twenty".to_string()));
    }

    #[test]
    fn test_delete_from_empty_tree() {
        let mut tree = BplusTree::<i32, String>::new(2);
        assert!(!tree.delete(10));
    }

    #[test]
    fn test_delete_all_elements() {
        let mut tree = BplusTree::new(2);
        let keys = vec![10, 20, 30, 40, 50];
        
        for &k in &keys {
            tree.insert(k, format!("value_{}", k));
        }
        
        for &k in &keys {
            assert!(tree.delete(k));
            assert_eq!(tree.search(&k), None);
        }
        
        assert_eq!(tree.root, None);
    }

    #[test]
    fn test_delete_and_reinsert() {
        let mut tree = BplusTree::new(2);
        
        tree.insert(10, "ten_v1".to_string());
        assert!(tree.delete(10));
        assert_eq!(tree.search(&10), None);
        
        tree.insert(10, "ten_v2".to_string());
        assert_eq!(tree.search(&10), Some(&"ten_v2".to_string()));
    }

    #[test]
    fn test_delete_simple_no_underflow() {
        let mut tree = BplusTree::new(2);
        
        // degree=2なので、葉は最大3個、最小1個（rootの場合は0個まで）
        tree.insert(10, "ten".to_string());
        tree.insert(20, "twenty".to_string());
        tree.insert(30, "thirty".to_string());
        
        // 3つあるので1つ削除してもunderflowしない
        assert!(tree.delete(20));
        assert_eq!(tree.search(&20), None);
        assert_eq!(tree.search(&10), Some(&"ten".to_string()));
        assert_eq!(tree.search(&30), Some(&"thirty".to_string()));
        
        assert_bplus_invariants(&tree);
    }

    #[test]
    fn test_delete_ascending_order() {
        let mut tree = BplusTree::new(3);
        
        for i in 1..=20 {
            tree.insert(i, format!("value_{}", i));
        }
        
        // 昇順で削除
        for i in 1..=20 {
            assert!(tree.delete(i));
            assert_eq!(tree.search(&i), None);
            
            // 残りの要素は検索できる
            for j in (i + 1)..=20 {
                assert_eq!(tree.search(&j), Some(&format!("value_{}", j)));
            }
            
            if i < 20 {
                assert_bplus_invariants(&tree);
            }
        }
        
        assert_eq!(tree.root, None);
    }

    #[test]
    fn test_delete_descending_order() {
        let mut tree = BplusTree::new(3);
        
        for i in 1..=20 {
            tree.insert(i, format!("value_{}", i));
        }
        
        // 降順で削除
        for i in (1..=20).rev() {
            assert!(tree.delete(i));
            assert_eq!(tree.search(&i), None);
            
            // 残りの要素は検索できる
            for j in 1..i {
                assert_eq!(tree.search(&j), Some(&format!("value_{}", j)));
            }
            
            if i > 1 {
                assert_bplus_invariants(&tree);
            }
        }
        
        assert_eq!(tree.root, None);
    }

    #[test]
    fn test_delete_random_order() {
        use rand::seq::SliceRandom;
        use rand::thread_rng;
        
        let mut tree = BplusTree::new(3);
        let mut keys: Vec<i32> = (1..=30).collect();
        let mut rng = thread_rng();
        
        // ランダム順で挿入
        for &k in &keys {
            tree.insert(k, format!("value_{}", k));
        }
        
        // ランダム順で削除
        keys.shuffle(&mut rng);
        for (count, &k) in keys.iter().enumerate() {
            assert!(tree.delete(k));
            assert_eq!(tree.search(&k), None);
            
            if count < keys.len() - 1 {
                assert_bplus_invariants(&tree);
            }
        }
        
        assert_eq!(tree.root, None);
    }

    #[test]
    fn test_delete_every_other() {
        let mut tree = BplusTree::new(2);
        
        for i in 1..=20 {
            tree.insert(i, format!("value_{}", i));
        }
        
        // 偶数を削除
        for i in (2..=20).step_by(2) {
            assert!(tree.delete(i));
            assert_eq!(tree.search(&i), None);
        }
        
        // 奇数は残っている
        for i in (1..=19).step_by(2) {
            assert_eq!(tree.search(&i), Some(&format!("value_{}", i)));
        }
        
        assert_bplus_invariants(&tree);
    }

    #[test]
    fn test_delete_with_merge() {
        let mut tree = BplusTree::new(2);
        
        // マージが発生するシナリオ
        for i in 1..=10 {
            tree.insert(i, format!("value_{}", i));
        }
        
        // 中央の要素を削除してマージを誘発
        for i in [5, 6, 4, 7, 3] {
            assert!(tree.delete(i));
            assert_bplus_invariants(&tree);
        }
        
        // 残りの要素は正しい
        for i in [1, 2, 8, 9, 10] {
            assert_eq!(tree.search(&i), Some(&format!("value_{}", i)));
        }
    }

    #[test]
    fn test_insert_delete_interleaved() {
        let mut tree = BplusTree::new(2);
        
        // 挿入と削除を交互に実行
        tree.insert(10, "v10".to_string());
        tree.insert(20, "v20".to_string());
        tree.insert(30, "v30".to_string());
        
        tree.delete(20);
        
        tree.insert(40, "v40".to_string());
        tree.insert(50, "v50".to_string());
        
        tree.delete(10);
        tree.delete(50);
        
        tree.insert(60, "v60".to_string());
        tree.insert(70, "v70".to_string());
        
        tree.delete(30);
        
        // 残っているのは40, 60, 70
        assert_eq!(tree.search(&40), Some(&"v40".to_string()));
        assert_eq!(tree.search(&60), Some(&"v60".to_string()));
        assert_eq!(tree.search(&70), Some(&"v70".to_string()));
        
        assert_eq!(tree.search(&10), None);
        assert_eq!(tree.search(&20), None);
        assert_eq!(tree.search(&30), None);
        assert_eq!(tree.search(&50), None);
        
        assert_bplus_invariants(&tree);
    }

    #[test]
    fn test_delete_invariants_each_step() {
        let mut tree = BplusTree::new(3);
        
        for i in 1..=50 {
            tree.insert(i, format!("value_{}", i));
        }
        
        for i in (1..=50).rev() {
            assert!(tree.delete(i));
            if i > 1 {
                assert_bplus_invariants(&tree);
            }
        }
    }

    #[test]
    fn test_delete_leaf_links() {
        let mut tree = BplusTree::new(2);
        
        // 複数の葉ノードが作成されるまで挿入
        for i in 1..=30 {
            tree.insert(i, format!("value_{}", i));
        }
        
        // いくつか削除
        for i in [5, 10, 15, 20, 25] {
            tree.delete(i);
        }
        
        // 葉のリンクが正しいことを確認
        assert_leaf_links(&tree);
        
        // 最も左の葉を見つけてチェーンを辿る
        let mut current = tree.root.unwrap();
        let leftmost_leaf = loop {
            let node = tree.pool.get(current);
            if node.is_leaf() {
                break current;
            }
            current = node.children()[0];
        };
        
        let mut collected_keys = Vec::new();
        let mut current_leaf = Some(leftmost_leaf);
        
        while let Some(leaf_id) = current_leaf {
            let leaf = tree.pool.get(leaf_id);
            collected_keys.extend(leaf.keys().clone());
            current_leaf = *leaf.next();
        }
        
        // 削除されたキー以外がすべて含まれている
        let expected: Vec<i32> = (1..=30).filter(|&x| ![5, 10, 15, 20, 25].contains(&x)).collect();
        assert_eq!(collected_keys, expected);
    }

    #[test]
    #[ignore]
    fn test_delete_large_time_limit() {
        let mut tree = BplusTree::new(4);
        let n = 50000;
        
        // 挿入
        for i in 1..=n {
            tree.insert(i, format!("value_{}", i));
        }
        
        // 削除
        let start = Instant::now();
        for i in 1..=n {
            assert!(tree.delete(i));
        }
        
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_secs_f64() <= 2.0,
            "delete took too long: {:?}",
            elapsed
        );
    }

    #[test]
    #[ignore]
    fn test_mixed_operations_large() {
        use rand::Rng;
        let mut tree = BplusTree::new(10);
        let mut rng = rand::thread_rng();
        let mut existing_keys = std::collections::HashSet::new();
        
        for _ in 0..100000 {
            let key = rng.gen_range(1..=10000);
            
            if rng.gen_bool(0.7) {
                // 70% 挿入
                if tree.insert(key, format!("v{}", key)) {
                    existing_keys.insert(key);
                }
            } else {
                // 30% 削除
                if tree.delete(key) {
                    existing_keys.remove(&key);
                }
            }
        }
        
        // 最終的な状態を確認
        for key in &existing_keys {
            assert_eq!(tree.search(key), Some(&format!("v{}", key)));
        }
        
        assert_bplus_invariants(&tree);
    }
}
