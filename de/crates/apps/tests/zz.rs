#[test]
fn n() {
    use seed::App;
    let mut n = diomedes_apps::nursery::Nursery::new();
    let (w, h) = n.size();
    let mut c = seed::Canvas::new(w, h);
    n.draw(&mut c);
    std::fs::write("/private/tmp/claude-501/-Users-johannm-cultivarOS/2e266cff-bf41-40cc-b935-102a802adba9/scratchpad/nursery.png", c.to_png()).unwrap();
}
