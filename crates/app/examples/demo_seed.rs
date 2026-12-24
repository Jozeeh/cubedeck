use std::fs;
use std::path::PathBuf;

use app::ops;
use app::schedule::ScheduleKind;
use app::state::{AppState, NewInstanceRequest};

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("root path"));
    let _ = fs::remove_dir_all(&root);
    let mut state = AppState::new();
    state.open_root(root.clone()).expect("open root");

    let jar = root.join("fake-paper.jar");
    fs::write(&jar, b"fake jar for demo").expect("jar");

    let pid = state
        .create_project("aurora-network", "Proxy Velocity con dos backends Paper y Fabric enlazados.")
        .expect("project");
    let _pid2 = state
        .create_project("skyblock-lab", "Servidor de islas y una copia limpia para probar cambios.")
        .expect("project 2");

    let req = NewInstanceRequest {
        name: "paper-1".into(),
        kind: "paper".into(),
        version: "1.21.4".into(),
        build: None,
        memory_mb: 2048,
        port: 25566,
        project_id: Some(pid),
        accept_eula: true,
        own_jar: Some(jar.clone()),
        flags: Some("-XX:+UseG1GC -XX:MaxGCPauseMillis=100".into()),
        java: Some("java".into()),
    };
    let iid = state.create_instance(&req).expect("instance 1");

    let req2 = NewInstanceRequest {
        name: "velocity-proxy".into(),
        kind: "velocity".into(),
        version: "3.4.0".into(),
        build: None,
        memory_mb: 1024,
        port: 25565,
        project_id: Some(pid),
        accept_eula: true,
        own_jar: Some(jar.clone()),
        flags: Some("-XX:+UseG1GC".into()),
        java: Some("java".into()),
    };
    let _iid2 = state.create_instance(&req2).expect("instance 2");

    let root2 = state.root.clone().unwrap();
    let inst = state.board.find_instance(iid).unwrap().clone();
    let dir = ops::resolve_dir(&root2, &inst.dir);

    fs::write(
        dir.join("config.yml"),
        "# AuroraCore · config principal\nstorage:\n  type: sqlite\n  path: \"plugins/AuroraCore/data.db\"\n  backup:\n    interval: 6h\n    keep: 12\nrewards:\n  cooldown: 90s\n  tiers:\n    bronze: 120\n    silver: 240\n    gold: 480\nannounce:\n  prefix: \"&#1F4A70[+]\"\n  sound: block.note_block.chime\n",
    )
    .expect("config.yml");
    fs::write(
        dir.join("rewards.yml"),
        "# Demo de avisos del validador\nrewards:\n    cooldown: 90s\n    tiers:\n        bronze: 120\n        silver: \"240\"\n        gold: 480\n    path: \"plugins/AuroraCore/rewards\"\n",
    )
    .expect("rewards.yml");

    let sp = dir.join("server.properties");
    let txt = fs::read_to_string(&sp).unwrap_or_default();
    let mut props = mc::Properties::parse(&txt);
    props.set("enable-rcon", "true");
    props.set("rcon.port", "25570");
    props.set("view-distance", "10");
    props.set("difficulty", "normal");
    props.set("motd", "AuroraCore · survival");
    props.set("custom.max-claims", "8");
    fs::write(&sp, props.render()).expect("server.properties");

    let plugins = jars::plugins_dir(&dir);
    fs::create_dir_all(&plugins).ok();
    for (n, size) in [
        ("AuroraCore-1.4.2.jar", 2048u64),
        ("LuckPerms-5.4.2.jar", 4096),
        ("Geyser-Spigot.jar", 8192),
        ("Vault.jar", 1024),
        ("WorldEdit.jar", 3072),
    ] {
        fs::write(plugins.join(n), vec![0u8; size as usize]).unwrap();
    }
    fs::write(plugins.join("aurora-events-0.9.1.jar.null"), vec![0u8; 512]).unwrap();
    fs::create_dir_all(plugins.join("AuroraCore")).unwrap();
    fs::write(
        plugins.join("AuroraCore").join("config.yml"),
        "storage:\n  type: sqlite\n",
    )
    .unwrap();

    {
        let conn = rusqlite::Connection::open(plugins.join("AuroraCore").join("data.db")).expect("data.db");
        conn.execute_batch(
            "CREATE TABLE rewards (
                 id INTEGER PRIMARY KEY,
                 player_uuid TEXT NOT NULL,
                 tier TEXT NOT NULL,
                 amount INTEGER NOT NULL,
                 claimed_at TEXT NOT NULL
             );
             CREATE TABLE players (
                 uuid TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 coins INTEGER NOT NULL DEFAULT 0,
                 claims INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE claims (
                 id INTEGER PRIMARY KEY,
                 player_uuid TEXT NOT NULL,
                 reward_id INTEGER NOT NULL,
                 status TEXT NOT NULL
             );
             INSERT INTO rewards (player_uuid, tier, amount, claimed_at) VALUES
                 ('a1c8…4f2', 'bronze', 120, '2026-12-20 12:04'),
                 ('a1c8…4f2', 'silver', 240, '2026-12-21 09:12'),
                 ('7b2e…91a', 'bronze', 120, '2026-12-21 18:40'),
                 ('7b2e…91a', 'gold', 480, '2026-12-22 11:52');
             INSERT INTO players (uuid, name, coins, claims) VALUES
                 ('a1c8…4f2', 'Alex', 480, 2),
                 ('7b2e…91a', 'Nyx', 150, 2);
             INSERT INTO claims (player_uuid, reward_id, status) VALUES
                 ('a1c8…4f2', 1, 'ok'),
                 ('a7e2…91a', 4, 'pending');",
        )
        .expect("seed data.db");
    }

    let bdir = ops::instance_backup_dir(&root2, &inst.name);
    ops::create_backup(&dir, &bdir, "manual").expect("backup 1");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    ops::create_backup(&dir, &bdir, "auto").expect("backup 2");

    state.add_schedule(iid, ScheduleKind::Restart, 4, 0, vec![]);
    state.add_schedule(iid, ScheduleKind::Backup, 3, 55, vec![]);
    state.log_event(Some(iid), "backup", "Backup del mundo · 412 MB");
    state.log_event(Some(iid), "info", "Reinicio nocturno · ok");
    state.log_event(Some(iid), "info", "Done (4.301s)! For help, type \"help\"");
    println!("SEEDED root={} iid={}", root2.display(), iid);
}
