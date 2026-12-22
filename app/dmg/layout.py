# The download window, for dmgbuild.
import os
app = defines["app"]; here = defines["dir"]
format = "ULFO"; filesystem = "HFS+"
files = [app]; symlinks = {"Applications": "/Applications"}
icon = defines["icon"]; background = os.path.join(here, "background.png")
window_rect = ((200, 160), (540, 380)); default_view = "icon-view"
show_toolbar = show_status_bar = show_sidebar = show_pathbar = show_tab_view = False
icon_size = 104; text_size = 13; arrange_by = None
icon_locations = {os.path.basename(app): (138, 188), "Applications": (402, 188)}
