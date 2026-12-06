//! #651 回归守卫：模型服务端挂死（接受连接、收请求、永不响应）时，
//! 正式调用（chat_json，即判断 / 路由 / 结构化路径）必须在有限时间内按
//! 既有超时语义失败（E_LLM_TIMEOUT，首 token 45s 默认档）——不得无限等待。
//!
//! 背景：#648 评测观察到的「单请求挂死 54min」在当前实现上不可复现
//! （2026-12-04 探针：挂死服务端下 45.0s 返回 E_LLM_TIMEOUT，max_retries=0 /
//! timeout_secs=120 同款评测配置）；评测看门狗 4 分钟杀掉的是多样本管线
//! （general 最多 6 步 × 45s）的累积静默，属逐调用有界的组合效应。
//! 本用例守住「无响应挂死必有界」这一不变量，防止超时语义回归。

use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

/// 挂死服务：监听后只读请求、不发任何响应字节
async fn serve_hang() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            if let Ok((mut sock, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    loop {
                        match tokio::io::AsyncReadExt::read(&mut sock, &mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {}
                        }
                    }
                    let _ = sock.shutdown().await;
                });
            }
        }
    });
    format!("http://{addr}/v1")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hung_server_chat_json_bounded_by_timeout_semantics() {
    // 与 #648 评测同款配置（max_retries=0、timeout_secs=120）
    let base = serve_hang().await;
    let cfg = an_llm::LlmConfig {
        base_url: base.clone(),
        model: "probe".into(),
        max_retries: 0,
        timeout_secs: 120,
        decision_max_tokens: None,
        generation_timeout_secs: None,
        ..Default::default()
    };
    let client = an_llm::LlmClient::new(cfg).unwrap();
    let schema = serde_json::json!({"type":"object","properties":{"a":{"type":"string"}}});
    let msgs = vec![
        an_llm::ChatMessage::system("s"),
        an_llm::ChatMessage::user("q"),
    ];
    let started = Instant::now();
    // 外层 90s 护栏：语义上界是首 token 45s；护栏留余量防 CI 抖动误伤
    let r = tokio::time::timeout(Duration::from_secs(90), async {
        client
            .chat_json::<serde_json::Value, _>(&msgs, "probe", &schema, |_| Ok(()))
            .await
    })
    .await;
    let elapsed = started.elapsed();
    let code = match &r {
        Err(_) => "ELAPSED(外层90s护栏触发：正式调用无界，回归！)".to_string(),
        Ok(Err(e)) => format!("err:{}", e.code),
        Ok(Ok(_)) => "ok".to_string(),
    };
    println!("chat_json elapsed = {:?}; code = {}", elapsed, code);
    assert!(
        matches!(&r, Ok(Err(e)) if e.code == "E_LLM_TIMEOUT"),
        "挂死服务端下应按既有超时语义返回 E_LLM_TIMEOUT，实际：{}（{:?}）",
        code,
        elapsed
    );
    assert!(
        elapsed < Duration::from_secs(60),
        "首 token 默认档 45s，实测 {:?} 偏离语义",
        elapsed
    );
}
