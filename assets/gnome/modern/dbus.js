/**
 * spawn-at — D-Bus interface definition and session export.
 */

import Gio from 'gi://Gio';

export const DBUS_IFACE = `
<node>
  <interface name="org.gnome.Shell.Extensions.SpawnAt">
    <property name="ProtocolVersion" type="u" access="read"/>
    <method name="ArmSpawn">
      <arg type="s" name="target_id" direction="in"/>
      <arg type="s" name="instructions_json" direction="in"/>
    </method>
    <method name="ArmSpawnEntry">
      <arg type="s" name="target_id" direction="in"/>
      <arg type="s" name="entry_key" direction="in"/>
      <arg type="s" name="instructions_json" direction="in"/>
    </method>
    <method name="DisarmSpawn">
      <arg type="s" name="target_id" direction="in"/>
      <arg type="b" name="disarmed" direction="out"/>
    </method>
    <method name="DisarmEntry">
      <arg type="s" name="target_id" direction="in"/>
      <arg type="s" name="entry_key" direction="in"/>
      <arg type="b" name="disarmed" direction="out"/>
    </method>
    <method name="ExecuteBatch">
      <arg type="s" name="target_id" direction="in"/>
      <arg type="s" name="instructions_json" direction="in"/>
    </method>
    <method name="GetCursor">
      <arg type="i" name="x" direction="out"/>
      <arg type="i" name="y" direction="out"/>
    </method>
    <method name="GetPointer">
      <arg type="i" name="x" direction="out"/>
      <arg type="i" name="y" direction="out"/>
    </method>
    <method name="GetWorkareas">
      <arg type="s" name="json_layout" direction="out"/>
    </method>
    <method name="GetLayout">
      <arg type="s" name="json_layout" direction="out"/>
    </method>
    <method name="GetWindows">
      <arg type="s" name="json_windows" direction="out"/>
    </method>
    <method name="MoveWindow">
      <arg type="s" name="app_id" direction="in"/>
      <arg type="i" name="x" direction="in"/>
      <arg type="i" name="y" direction="in"/>
    </method>
    <method name="FocusWindow">
      <arg type="s" name="target" direction="in"/>
      <arg type="b" name="success" direction="out"/>
    </method>
    <method name="DefocusWindow">
      <arg type="s" name="target" direction="in"/>
      <arg type="s" name="mode" direction="in"/>
      <arg type="s" name="destination" direction="in"/>
      <arg type="b" name="success" direction="out"/>
    </method>
    <method name="SetWindowState">
      <arg type="s" name="target" direction="in"/>
      <arg type="s" name="state" direction="in"/>
      <arg type="b" name="success" direction="out"/>
    </method>
    <method name="CloseWindow">
      <arg type="s" name="target" direction="in"/>
      <arg type="b" name="success" direction="out"/>
    </method>
    <method name="SetLogging">
      <arg type="b" name="enabled" direction="in"/>
    </method>
    <method name="X11MarkerReport">
      <arg type="u" name="xid" direction="in"/>
      <arg type="s" name="state" direction="in"/>
      <arg type="u" name="w" direction="in"/>
      <arg type="u" name="h" direction="in"/>
      <arg type="d" name="draw_ms" direction="in"/>
      <arg type="d" name="quiet_ms" direction="in"/>
    </method>
    <signal name="WorkareaChanged"/>
    <signal name="SpawnClaimed">
      <arg type="s" name="target_id"/>
      <arg type="b" name="success"/>
      <arg type="t" name="window_id"/>
      <arg type="i" name="x"/>
      <arg type="i" name="y"/>
      <arg type="u" name="w"/>
      <arg type="u" name="h"/>
      <arg type="b" name="size_raised"/>
      <arg type="s" name="error"/>
    </signal>
    <signal name="ResizeOutcome">
      <arg type="s" name="target_id"/>
      <arg type="s" name="outcome"/>
      <arg type="u" name="final_w"/>
      <arg type="u" name="final_h"/>
      <arg type="u" name="waited_ms"/>
      <arg type="s" name="reason"/>
    </signal>
    <signal name="X11MarkerArm">
      <arg type="s" name="helper"/>
      <arg type="u" name="xid"/>
      <arg type="u" name="w"/>
      <arg type="u" name="h"/>
    </signal>
    <signal name="X11MarkerShown">
      <arg type="s" name="helper"/>
      <arg type="u" name="xid"/>
    </signal>
  </interface>
</node>`;

export class DBusManager {
    constructor(target) {
        this._target = target;
        this._dbusImpl = null;
    }

    export(bus = Gio.DBus.session, path = '/org/gnome/Shell/Extensions/SpawnAt') {
        try {
            this._dbusImpl = Gio.DBusExportedObject.wrapJSObject(DBUS_IFACE, this._target);
            this._dbusImpl.export(bus, path);
        } catch (e) {
            console.error(`[SpawnAt] Failed to export D-Bus interface: ${e}`);
        }
    }

    emitSignal(name, params = null) {
        this._dbusImpl?.emit_signal(name, params);
    }

    unexport() {
        if (this._dbusImpl) {
            try { this._dbusImpl.unexport(); } catch (_e) {}
            this._dbusImpl = null;
        }
    }
}
