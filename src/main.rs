use b_tree::bplus::BplusTree;
use std::time::Instant;

fn main() {
    println!("=== B+Tree Demo ===\n");

    // 基本的な操作のデモ
    demo_basic_operations();
    println!();

    // パフォーマンステスト
    demo_performance();
    println!();

    // 実用例
    demo_practical_use();
}

fn demo_basic_operations() {
    println!("--- 基本操作のデモ ---");
    let mut tree = BplusTree::new(3);

    // 挿入
    println!("10個の要素を挿入...");
    for i in 1..=10 {
        tree.insert(i, format!("value_{}", i));
    }

    // 検索
    println!("キー5を検索: {:?}", tree.search(&5));
    println!("キー15を検索: {:?}", tree.search(&15));

    // 削除
    println!("キー5を削除: {}", tree.delete(5));
    println!("キー5を再検索: {:?}", tree.search(&5));

    // 更新（削除してから挿入）
    println!("キー3の値を更新...");
    tree.delete(3);
    tree.insert(3, "updated_value".to_string());
    println!("キー3の新しい値: {:?}", tree.search(&3));
}

fn demo_performance() {
    println!("--- パフォーマンステスト ---");

    let sizes = vec![1_000, 10_000, 100_000];
    let degrees = vec![4, 10, 50];

    for &degree in &degrees {
        for &n in &sizes {
            let mut tree = BplusTree::new(degree);

            // 挿入
            let start = Instant::now();
            for i in 1..=n {
                tree.insert(i, format!("value_{}", i));
            }
            let insert_time = start.elapsed();

            // 検索
            let start = Instant::now();
            for i in 1..=n {
                let _ = tree.search(&i);
            }
            let search_time = start.elapsed();

            // 削除
            let start = Instant::now();
            for i in 1..=n {
                tree.delete(i);
            }
            let delete_time = start.elapsed();

            println!(
                "degree={:2}, n={:6} | insert: {:6.2}ms, search: {:6.2}ms, delete: {:6.2}ms",
                degree,
                n,
                insert_time.as_secs_f64() * 1000.0,
                search_time.as_secs_f64() * 1000.0,
                delete_time.as_secs_f64() * 1000.0
            );
        }
    }
}

fn demo_practical_use() {
    println!("--- 実用例: ユーザーデータベース ---");

    #[derive(Debug, Clone)]
    struct User {
        name: String,
        email: String,
        age: u32,
    }

    let mut user_db = BplusTree::new(5);

    // ユーザーID（整数）をキーとして使用
    let users = vec![
        (101, User { name: "Alice".into(), email: "alice@example.com".into(), age: 25 }),
        (102, User { name: "Bob".into(), email: "bob@example.com".into(), age: 30 }),
        (103, User { name: "Charlie".into(), email: "charlie@example.com".into(), age: 35 }),
        (104, User { name: "David".into(), email: "david@example.com".into(), age: 28 }),
        (105, User { name: "Eve".into(), email: "eve@example.com".into(), age: 22 }),
    ];

    // ユーザーを登録
    for (id, user) in users {
        user_db.insert(id, user);
    }

    // ユーザーを検索
    if let Some(user) = user_db.search(&103) {
        println!("ユーザー103: {:?}", user);
    }

    // ユーザーを削除
    if user_db.delete(102) {
        println!("ユーザー102を削除しました");
    }

    // 削除されたことを確認
    match user_db.search(&102) {
        Some(_) => println!("ユーザー102はまだ存在します"),
        None => println!("ユーザー102は見つかりません"),
    }

    println!("\n残りのユーザー:");
    for id in [101, 103, 104, 105] {
        if let Some(user) = user_db.search(&id) {
            println!("  ID {}: {} ({}歳)", id, user.name, user.age);
        }
    }
}
