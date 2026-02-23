pub type NodeId = usize;

#[derive(Debug)]
pub struct LeafNode<K, V> {
    pub keys: Vec<K>,
    pub values: Vec<V>,
    pub prev: Option<NodeId>,
    pub next: Option<NodeId>,
}

#[derive(Debug)]
pub struct InternalNode<K> {
    pub keys: Vec<K>,
    pub children: Vec<NodeId>,
}

// internalなら，keysはそれぞれすぐ右の部分木の葉の最小のkeyを持つ
// 葉ならそのまま
#[derive(Debug)]
pub enum Node<K, V> {
    Leaf(LeafNode<K, V>),
    Internal(InternalNode<K>),
}

macro_rules! unwrap_leaf {
    ($self:expr, $caller:expr) => {
        match $self {
            Node::Leaf(leaf) => leaf,
            _ => panic!("{} called on internal node at {}:{}", $caller, file!(), line!()),
        }
    };
}

macro_rules! unwrap_internal {
    ($self:expr, $caller:expr) => {
        match $self {
            Node::Internal(internal) => internal,
            _ => panic!("{} called on leaf node at {}:{}", $caller, file!(), line!()),
        }
    };
}

impl<K, V> Node<K, V> {
    pub fn new_leaf() -> Self {
        Node::Leaf(LeafNode {
            keys: Vec::new(),
            values: Vec::new(),
            prev: None,
            next: None,
        })
    }

    pub fn new_internal() -> Self {
        Node::Internal(InternalNode {
            keys: Vec::new(),
            children: Vec::new(),
        })
    }

    #[inline]
    pub fn is_leaf(&self) -> bool {
        matches!(self, Node::Leaf(_))
    }

    #[inline]
    pub fn keys(&self) -> &Vec<K> {
        match self {
            Node::Leaf(leaf) => &leaf.keys,
            Node::Internal(internal) => &internal.keys,
        }
    }

    #[inline]
    pub fn keys_mut(&mut self) -> &mut Vec<K> {
        match self {
            Node::Leaf(leaf) => &mut leaf.keys,
            Node::Internal(internal) => &mut internal.keys,
        }
    }

    #[inline]
    pub fn as_leaf(&self) -> &LeafNode<K, V> {
        unwrap_leaf!(self, "as_leaf")
    }

    #[inline]
    pub fn as_leaf_mut(&mut self) -> &mut LeafNode<K, V> {
        unwrap_leaf!(self, "as_leaf_mut")
    }

    #[inline]
    pub fn values(&self) -> &Vec<V> {
        &unwrap_leaf!(self, "values").values
    }

    #[inline]
    pub fn values_mut(&mut self) -> &mut Vec<V> {
        &mut unwrap_leaf!(self, "values_mut").values
    }

    #[inline]
    pub fn prev(&self) -> &Option<NodeId> {
        &unwrap_leaf!(self, "prev").prev
    }

    #[inline]
    pub fn prev_mut(&mut self) -> &mut Option<NodeId> {
        &mut unwrap_leaf!(self, "prev_mut").prev
    }

    #[inline]
    pub fn next(&self) -> &Option<NodeId> {
        &unwrap_leaf!(self, "next").next
    }

    #[inline]
    pub fn next_mut(&mut self) -> &mut Option<NodeId> {
        &mut unwrap_leaf!(self, "next_mut").next
    }

    #[inline]
    pub fn as_internal(&self) -> &InternalNode<K> {
        unwrap_internal!(self, "as_internal")
    }

    #[inline]
    pub fn as_internal_mut(&mut self) -> &mut InternalNode<K> {
        unwrap_internal!(self, "as_internal_mut")
    }

    #[inline]
    pub fn children(&self) -> &Vec<NodeId> {
        &unwrap_internal!(self, "children").children
    }

    #[inline]
    pub fn children_mut(&mut self) -> &mut Vec<NodeId> {
        &mut unwrap_internal!(self, "children_mut").children
    }
}
