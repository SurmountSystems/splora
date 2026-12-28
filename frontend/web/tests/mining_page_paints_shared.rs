//! Mining page paints shared pools shells. The pools control routes to `/mining`.

fn views_source() -> &'static str {
    include_str!("../src/views.rs")
}

fn component_body<'a>(src: &'a str, name: &str) -> &'a str {
    let marker = format!("fn {name}(");
    let start = src
        .find(&marker)
        .unwrap_or_else(|| panic!("{name} is missing from views.rs"));
    let after_name = &src[start..];
    let brace_rel = after_name
        .find('{')
        .unwrap_or_else(|| panic!("{name} has no body"));
    let body_start = start + brace_rel + 1;
    let mut depth = 1i32;
    for (offset, ch) in src[body_start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &src[body_start..body_start + offset];
                }
            }
            _ => {}
        }
    }
    panic!("{name} body is not closed");
}

fn code_has_call(body: &str, call: &str) -> bool {
    body.lines().any(|line| {
        let code = line.split("//").next().unwrap_or(line);
        code.contains(call)
    })
}

#[test]
fn mining_page_paints_shared() {
    let pools = splora_frontend_shared::pools_screen_after_pools_control();
    assert!(pools.pools_screen_active);
    let pie = splora_frontend_shared::shows_the_pools_pie_chart();
    let latest = splora_frontend_shared::shows_the_latest_blocks();
    let adjustments = splora_frontend_shared::shows_the_latest_adjustments();
    let reward = splora_frontend_shared::shows_the_reward_stats_for_the_last_144_blocks();
    let difficulty = splora_frontend_shared::shows_the_difficulty_adjustment_stats();
    assert_eq!(pie, splora_web::paint_shows_the_pools_pie_chart());
    assert_eq!(latest, splora_web::paint_shows_the_latest_blocks());
    assert_eq!(
        adjustments,
        splora_web::paint_shows_the_latest_adjustments()
    );
    assert_eq!(
        reward,
        splora_web::paint_shows_the_reward_stats_for_the_last_144_blocks()
    );
    assert_eq!(
        difficulty,
        splora_web::paint_shows_the_difficulty_adjustment_stats()
    );

    let pools_markup = splora_web::pools_screen_markup();
    assert!(
        pools_markup.contains(r#"id="btn-pools""#),
        "pools control id is missing: {pools_markup}"
    );
    assert!(
        pools_markup.contains("/mining"),
        "pools control must route to /mining: {pools_markup}"
    );

    let markup = splora_web::mining_page_markup();
    assert!(
        markup.contains(r#"id="btn-pools""#),
        "mining page must paint the pools control: {markup}"
    );
    assert!(
        markup.contains("/mining"),
        "mining page must wire pools to /mining: {markup}"
    );
    assert!(
        markup.contains(pie),
        "mining page must paint pools pie token: {markup}"
    );
    assert!(
        markup.contains(latest),
        "mining page must paint latest-blocks token: {markup}"
    );
    assert!(
        markup.contains(adjustments),
        "mining page must paint latest-adjustments token: {markup}"
    );
    assert!(
        markup.contains(reward),
        "mining page must paint reward-stats token: {markup}"
    );
    assert!(
        markup.contains(difficulty),
        "mining page must paint difficulty token: {markup}"
    );
    assert_ne!(markup.trim(), "not-served");

    let mining = component_body(views_source(), "MiningPage");
    assert!(
        code_has_call(mining, "mining_page_markup("),
        "MiningPage must paint mining_page_markup: {mining}"
    );
}
