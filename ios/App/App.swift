import SwiftUI
import UserNotifications

@main final class AppDelegate: UIResponder, UIApplicationDelegate {
    static let browser: Browser = {
        #if DEBUG
        Rehearsal.prepare()
        #endif
        return Browser()
    }()
    func application(_ a: UIApplication, didFinishLaunchingWithOptions o: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        Blocker.shared.strict = UserDefaults.standard.bool(forKey: "strict")
        Task { await Blocker.shared.ready() }
        // Once the opening is over.
        Task { try? await Task.sleep(for: .seconds(1.2)); await Warm.up(Self.browser, Frame.stage); await Self.browser.history.warm() }
        return true
    }
    func applicationDidReceiveMemoryWarning(_ a: UIApplication) { Self.browser.relax() }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var cover: Curtain?
    func scene(_ s: UIScene, willConnectTo session: UISceneSession, options o: UIScene.ConnectionOptions) {
        guard let s = s as? UIWindowScene else { return }
        let w = UIWindow(windowScene: s), b = AppDelegate.browser
        w.overrideUserInterfaceStyle = .dark; w.backgroundColor = UIColor(Look.bg); w.tintColor = UIColor(Look.accent)
        w.rootViewController = Frame(b); w.makeKeyAndVisible(); window = w
        #if DEBUG
        Rehearsal.play(b)
        #endif
        Door.knock = { Frame.come(in: $0, b) }
        if let d = o.shortcutItem.flatMap({ Door(rawValue: $0.type) }) { Door.open(d) }
        for u in o.urlContexts.map(\.url) + o.userActivities.compactMap(\.webpageURL) { arrive(u) }
    }
    func scene(_ s: UIScene, openURLContexts c: Set<UIOpenURLContext>) { for c in c { arrive(c.url) } }
    /// A page you had open on another device.
    func scene(_ s: UIScene, continue a: NSUserActivity) { if let u = a.webpageURL { arrive(u) } }
    func windowScene(_ s: UIWindowScene, performActionFor i: UIApplicationShortcutItem) async -> Bool { guard let d = Door(rawValue: i.type) else { return false }; Door.open(d); return true }
    private func arrive(_ u: URL) { if let d = Door(u) { Door.open(d) } else { if Frame.stage.overview { Frame.stage.reset() }; Frame.stage.postpone(); AppDelegate.browser.arrive(u) } }
    // Private tabs don't show in the app switcher.
    func sceneWillResignActive(_ s: UIScene) {
        let b = AppDelegate.browser
        Frame.stage.awake = false
        // Not while iOS asks who you are, or when it's locked: then there is nothing to hide.
        guard b.isPrivate, !b.sealed, !Lock.busy, cover == nil, let window else { return }
        let v = Curtain(frame: window.bounds); window.addSubview(v); cover = v
    }
    func sceneDidBecomeActive(_ s: UIScene) {
        Frame.stage.awake = true; AppDelegate.browser.tidy(); AppDelegate.browser.prefs.here(); Frame.stage.rest(); Onion.shared.back(Browser.store)
        guard let c = cover else { return }
        cover = nil
        // First what lies behind is drawn, locked if it should be. Then this goes away.
        Task { try? await Task.sleep(for: .milliseconds(50)); c.open() }
    }
    /// Back again: the galaxy rises a little and a wave runs through it, so you can see that the app is awake.
    func sceneWillEnterForeground(_ s: UIScene) { let g = Frame.stage; if g.opened, g.intro == nil, !g.overview, !Motion.calm { g.galaxy.dip(46, dark: 0.55); g.galaxy.ring(0.7) } }
    func sceneDidEnterBackground(_ s: UIScene) {
        let b = AppDelegate.browser
        if b.prefs.brief, !b.privates.isEmpty { b.closeAll(private: true); Frame.stage.reset() }
        b.meter.stop(); b.seal(); Onion.shared.rest()
        b.save(now: true)
        if b.prefs.weekly { let t = UIApplication.shared.beginBackgroundTask(); Task { await Weekly.plan(b.prefs); UIApplication.shared.endBackgroundTask(t) } }
        if !b.isPrivate { Task { await b.current.picture() } }
    }
}

/// The logo on black, exactly as iOS shows it while the app starts. So the two look like one.
final class Curtain: UIView {
    private let mark = UIImageView(image: UIImage(named: "LaunchMark"))
    override init(frame: CGRect) { super.init(frame: frame); backgroundColor = UIColor(Look.bg); autoresizingMask = [.flexibleWidth, .flexibleHeight]; addSubview(mark); isAccessibilityElement = false; accessibilityElementsHidden = true }
    required init?(coder: NSCoder) { fatalError() }
    override func layoutSubviews() { super.layoutSubviews(); mark.bounds.size = CGSize(width: Mark.size, height: Mark.size); mark.center = CGPoint(x: bounds.midX, y: bounds.midY) }
    /// For a page: the logo comes a little closer and is gone.
    func open() {
        isUserInteractionEnabled = false
        UIView.animate(withDuration: 0.34, delay: 0, options: [.curveEaseOut]) { self.alpha = 0; if !Motion.calm { self.mark.transform = CGAffineTransform(scaleX: 1.16, y: 1.16) } } completion: { _ in self.removeFromSuperview() }
    }
    /// For the home screen: dots already lie where the logo was, and take over from it.
    func handOver() {
        isUserInteractionEnabled = false; backgroundColor = .clear
        UIView.animate(withDuration: 0.09) { self.mark.alpha = 0 } completion: { _ in self.removeFromSuperview() }
    }
}

/// Holds the screens, and keeps the clock and battery readable over every page.
final class Frame: UIViewController {
    static let stage = Stage()
    private let browser: Browser, inner: UIHostingController<Root>
    init(_ b: Browser) { browser = b; Self.stage.browser = b; if !b.prefs.introduced { Self.stage.intro = -1 } else { Self.stage.barred = true }; inner = UIHostingController(rootView: Root(browser: b, stage: Self.stage)); super.init(nibName: nil, bundle: nil) }
    required init?(coder: NSCoder) { fatalError() }
    override func viewDidLoad() {
        super.viewDidLoad()
        addChild(inner); view.addSubview(inner.view); inner.view.frame = view.bounds; inner.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]; inner.view.backgroundColor = .clear; inner.didMove(toParent: self)
        watch()
        let c = Curtain(frame: view.bounds); view.addSubview(c)
        Self.stage.lift = { [weak c] _ in Task { try? await Task.sleep(for: .milliseconds(40)); Motion.calm ? c?.open() : c?.handOver() } }
        // On a page there is no ball to wait for. And if the graphics chip never answers, the app opens anyway.
        let page = !browser.current.atHome && Self.stage.intro == nil
        Task { try? await Task.sleep(for: .milliseconds(page ? 120 : 1500)); if !Self.stage.opened { withAnimation(Motion.move) { Self.stage.opened = true }; c.open() } }
    }
    /// You came in from a widget, Control Center, the app icon or Siri. Private tabs still ask who you are.
    static func come(in d: Door, _ b: Browser) {
        guard stage.intro == nil else { return }
        b.panel = nil; b.sharing = nil; b.typing = false; b.speeding = false; b.unname(); if d != .speed { b.probing = false }; if stage.overview { stage.reset() }
        if d == .hidden { if !b.isPrivate || !b.current.atHome { b.newTab(private: true) }; return }
        if b.isPrivate { b.show(private: false) }
        if d == .speed { b.speed(start: true); return }
        if d == .report { coming?.cancel(); coming = Task { for _ in 0..<200 where !stage.opened { try? await Task.sleep(for: .milliseconds(20)) }; if !Task.isCancelled { b.panel = .report } }; return }
        if !b.current.atHome || b.current.leaving { b.newTab() }
        guard d == .search else { return }
        coming?.cancel(); coming = Task {
            // The keyboard comes when the bar is there to receive it.
            for _ in 0..<200 where !(stage.opened && stage.awake) { try? await Task.sleep(for: .milliseconds(20)) }
            try? await Task.sleep(for: .milliseconds(140)); if !Task.isCancelled, stage.awake { withAnimation(Motion.move) { b.typing = true } }
        }
    }
    private static var coming: Task<Void, Never>?
    private func watch() {
        withObservationTracking { light = browser.current.topIsLight && !Self.stage.overview && !browser.typing; bare = Self.stage.wide } onChange: { [weak self] in Task { @MainActor in self?.watch() } }
    }
    /// After a pull the page needs a moment to get back under the clock.
    private var light = false { didSet { if light != oldValue { let wait = light && browser.current.pulling ? 100 : 0; Task { if wait > 0 { try? await Task.sleep(for: .milliseconds(wait)) }; UIView.animate(withDuration: 0.25) { self.setNeedsStatusBarAppearanceUpdate() } } } } }
    private var bare = false { didSet { if bare != oldValue { UIView.animate(withDuration: 0.25) { self.setNeedsStatusBarAppearanceUpdate() } } } }
    override var prefersStatusBarHidden: Bool { bare }
    override var preferredStatusBarUpdateAnimation: UIStatusBarAnimation { .fade }
    override var childForStatusBarHidden: UIViewController? { nil }
    override var preferredStatusBarStyle: UIStatusBarStyle { light ? .darkContent : .lightContent }
    override var childForStatusBarStyle: UIViewController? { nil }
}
