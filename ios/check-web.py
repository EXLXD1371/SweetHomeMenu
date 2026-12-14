"""Exercise the packaged Vue app against the same Rust ABI in a disposable Linux WebKit view."""
import ctypes as c
import json
import tempfile
from pathlib import Path
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
gi.require_version("JavaScriptCore", "4.1")
from gi.repository import Gtk, GLib, WebKit2, JavaScriptCore as JS

base = Path(__file__).resolve().parents[1]
app = base / "ios/xtool/SweetHomeMenu.app"
core = c.CDLL(str(base / "target/release/libsweethome_ios.so"))
core.shm_call.argtypes = [c.c_char_p] * 4
core.shm_call.restype = c.c_void_p
core.shm_free.argtypes = [c.c_void_p]
core.shm_free.restype = None
db = tempfile.TemporaryDirectory()
calls = set()
passed = False


def handle(manager, message, reply):
    body = message.to_string()
    request = json.loads(body)
    assert request["command"] == "menu_request"
    calls.add(request["args"]["request"]["action"])
    ptr = core.shm_call(db.name.encode(), bytes(app / "images"), body.encode(), b"")
    try:
        response = c.string_at(ptr).decode()
    finally:
        core.shm_free(ptr)
    reply.return_value(JS.Value.new_string(message.get_context(), response))
    return True


def checked(view, task):
    global passed
    result = view.evaluate_javascript_finish(task).to_string()
    if result.startswith("OK"):
        print(result, sorted(calls), flush=True)
        passed = {"snapshot", "read_thumbnail", "summarize"} <= calls
        Gtk.main_quit()
    elif result.startswith("ERROR"):
        print(result[:160])
        Gtk.main_quit()


def poll():
    view.evaluate_javascript("""
        (() => {
          const q = sel => document.querySelector(sel)
          const cards = document.querySelectorAll('.dish-card')
          if (document.body.innerText.includes('无法读取菜单')) return 'ERROR ' + document.body.innerText
          if (cards.length !== 663 || !q('.dish-image img')?.naturalWidth) return 'wait'
          if (!q('.card-check input').checked) { q('.card-check input').click(); return 'select' }
          if (!q('#summary-title')) { q('.selection-actions .primary').click(); return 'summarize' }
          if (!q('.summary-text')?.value) return 'wait'
          if (document.documentElement.scrollWidth > window.innerWidth + 1) return 'ERROR horizontal overflow'
          return 'OK cards=' + cards.length + ' width=' + innerWidth + ' summary=' + q('.summary-text').value.length
        })()
        """, -1, None, None, None, checked)
    return True


manager = WebKit2.UserContentManager()
manager.connect("script-message-with-reply-received::sweetHome", handle)
assert manager.register_script_message_handler_with_reply("sweetHome", None)
view = WebKit2.WebView.new_with_user_content_manager(manager)
view.get_settings().set_enable_write_console_messages_to_stdout(True)
window = Gtk.Window()
window.set_default_size(390, 844)
window.add(view)
window.show_all()
view.load_uri((app / "Web/index.html").as_uri())
GLib.timeout_add(500, poll)
GLib.timeout_add_seconds(150, Gtk.main_quit)
Gtk.main()
db.cleanup()
if not passed:
    raise SystemExit("WebKit check failed: " + str(calls))
