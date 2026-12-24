// Only Swift can tell the system that a widget has something new to show, so Aphelion calls this.
import WidgetKit
@_cdecl("aphelion_reload_widgets") public func reload() { WidgetCenter.shared.reloadAllTimelines() }
