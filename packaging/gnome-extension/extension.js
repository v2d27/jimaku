// The Ubuntu AppIndicators extension opens the menu on a left click and does not tell the app which button was used.
// This catches the left click on the Jimaku icon before it gets there, and starts or stops the subtitles.
// Everything else, including the right click, stays as it is.

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

function isJimaku(actor) {
    for (; actor; actor = actor.get_parent()) {
        if (actor._indicator)
            return actor._indicator.id === 'jimaku';
    }
    return false;
}

function toggle() {
    const path = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'jimaku.sock']);
    new Gio.SocketClient().connect_async(Gio.UnixSocketAddress.new(path), null, (client, result) => {
        try {
            const connection = client.connect_finish(result);
            connection.get_output_stream().write_all('toggle\n', null);
            connection.close(null);
        } catch (e) {
            console.warn(`Jimaku: click not sent: ${e.message}`);
        }
    });
}

export default class Jimaku extends Extension {
    enable() {
        this._handler = Main.panel.connect('captured-event', (_panel, event) => {
            const type = event.type();
            if ((type !== Clutter.EventType.BUTTON_PRESS && type !== Clutter.EventType.BUTTON_RELEASE) ||
                event.get_button() !== Clutter.BUTTON_PRIMARY ||
                !isJimaku(global.stage.get_event_actor(event)))
                return Clutter.EVENT_PROPAGATE;
            if (type === Clutter.EventType.BUTTON_PRESS) {
                // An open menu closes, as with every other click outside of it.
                Main.panel.menuManager.activeMenu?.close();
                toggle();
            }
            return Clutter.EVENT_STOP;
        });
    }

    disable() {
        Main.panel.disconnect(this._handler);
        this._handler = null;
    }
}
