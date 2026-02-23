use super::node::{Node, NodeId};

#[derive(Debug)]
pub struct NodePool<K, V> {
    nodes: Vec<Node<K, V>>,
    free_ids: Vec<NodeId>,
}

impl<K, V> NodePool<K, V> {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            free_ids: Vec::new(),
        }
    }

    fn alloc_impl(&mut self, node: Node<K, V>) -> NodeId {
        if let Some(id) = self.free_ids.pop() {
            self.nodes[id] = node;
            id
        } else {
            let id = self.nodes.len();
            self.nodes.push(node);
            id
        }
    }

    pub fn alloc_leaf(&mut self) -> (NodeId, &mut Node<K, V>) {
        let id = self.alloc_impl(Node::new_leaf());
        (id, &mut self.nodes[id])
    }

    pub fn alloc_internal(&mut self) -> (NodeId, &mut Node<K, V>) {
        let id = self.alloc_impl(Node::new_internal());
        (id, &mut self.nodes[id])
    }

    pub fn get(&self, id: NodeId) -> &Node<K, V> {
        &self.nodes[id]
    }

    pub fn get_mut(&mut self, id: NodeId) -> &mut Node<K, V> {
        &mut self.nodes[id]
    }

    pub fn free(&mut self, id: NodeId) {
        self.free_ids.push(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alloc_leaf() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id, node) = pool.alloc_leaf();
        assert_eq!(id, 0);
        assert!(node.is_leaf());
    }

    #[test]
    fn test_alloc_internal() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id, node) = pool.alloc_internal();
        assert_eq!(id, 0);
        assert!(!node.is_leaf());
    }

    #[test]
    fn test_multiple_alloc() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id1, _) = pool.alloc_leaf();
        let (id2, _) = pool.alloc_leaf();
        let (id3, _) = pool.alloc_internal();
        
        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        assert_eq!(id3, 2);
    }

    #[test]
    fn test_free_and_reuse() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id1, _) = pool.alloc_leaf();
        pool.alloc_leaf();
        pool.free(id1);
        let (id3, _) = pool.alloc_leaf();

        assert_eq!(id3, id1);
    }

    #[test]
    fn test_get() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id, _) = pool.alloc_leaf();
        
        let node = pool.get(id);
        assert!(node.is_leaf());
    }

    #[test]
    fn test_get_mut() {
        let mut pool = NodePool::<i32, i32>::new();
        let (id, _) = pool.alloc_leaf();
        
        let node = pool.get_mut(id);
        node.keys_mut().push(42);
        
        assert_eq!(pool.get(id).keys()[0], 42);
    }
}
