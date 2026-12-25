/* Throwaway test client (CC-X11-LONGHOLD-CRASH-04).  xlife MODE DELAY_MS [never|black] [HOLD_S]
 * Maps a 640x480 X11 window (class "xlife"). DELAY_MS after its MapNotify it does MODE to itself:
 *   stay     nothing (control)
 *   destroy  XDestroyWindow, then exits 1 s later
 *   unmap    XWithdrawWindow (unmap + synthetic UnmapNotify: Mutter unmanages it), stays connected
 *   exit     _exit(0) at once: the X server destroys the window with the connection
 *   iconify  XIconifyWindow (minimize request), stays
 *   desktop  _NET_WM_DESKTOP client message to the root: move to workspace 1, stays
 *   move     XMoveWindow to (2100,100): onto a second monitor if there is one, stays
 * "never" (default) gives the window no background and never draws; "black" gives it a black background.
 * After HOLD_S seconds (default 12) from the map it destroys the window and exits.
 * Times on stderr are CLOCK_MONOTONIC ms, the clock of the Shell's mono_ms. Refuses any display but
 * the private one (guard.h). */
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "guard.h"

static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e3 + t.tv_nsec / 1e6; }

int main(int argc, char **argv)
{
    if (argc < 3) { fprintf(stderr, "usage: xlife MODE DELAY_MS [never|black] [HOLD_S]\n"); return 2; }
    const char *mode = argv[1];
    double delay = atof(argv[2]);
    /* DRAW: never | black | never-fixed | black-fixed ("-fixed": see the size hints below) */
    int black = argc > 3 && !strncmp(argv[3], "black", 5);
    int fixed = argc > 3 && strstr(argv[3], "-fixed") != NULL;
    double hold = argc > 4 ? atof(argv[4]) * 1000 : 12000;
    if (!guard_ok("xlife")) return 4;
    Display *d = XOpenDisplay(NULL); if (!d) return 3;
    int s = DefaultScreen(d);
    XSetWindowAttributes at = { .background_pixmap = None, .background_pixel = BlackPixel(d, s),
                                .event_mask = ExposureMask | StructureNotifyMask };
    unsigned long mask = (black ? CWBackPixel : CWBackPixmap) | CWEventMask;
    Window w = XCreateWindow(d, RootWindow(d, s), 0, 0, 640, 480, 0, CopyFromParent, InputOutput, CopyFromParent, mask, &at);
    XClassHint ch = { "xlife", "xlife" }; XSetClassHint(d, w, &ch);
    XStoreName(d, w, "xlife");
    /* "-fixed": min size = max size = 640x480, so the window cannot take the size spawn-at asks
     * for (like many splash screens); the texture never matches and the X11 gate waits its full cap. */
    if (fixed) {
        XSizeHints *h = XAllocSizeHints();
        h->flags = PMinSize | PMaxSize; h->min_width = h->max_width = 640; h->min_height = h->max_height = 480;
        XSetWMNormalHints(d, w, h); XFree(h);
        fprintf(stderr, "xlife fixed 640x480\n");
    }
    Atom del = XInternAtom(d, "WM_DELETE_WINDOW", False); XSetWMProtocols(d, w, &del, 1);
    XMapWindow(d, w); XFlush(d);
    double t_req = now(), mapped = -1;
    int done = 0;
    fprintf(stderr, "xlife req-map t=%.1f mode=%s delay=%.0f draw=%s win=0x%lx\n", t_req, mode, delay, black ? "black" : "never", w);
    for (;;) {
        while (XPending(d)) {
            XEvent e; XNextEvent(d, &e);
            if (e.type == MapNotify && mapped < 0) { mapped = now(); fprintf(stderr, "xlife mapped t=%.1f after_req=%.1f\n", mapped, mapped - t_req); }
            if (e.type == DestroyNotify && e.xdestroywindow.window == w) { fprintf(stderr, "xlife destroyed t=%.1f\n", now()); }
            if (e.type == ClientMessage && (Atom)e.xclient.data.l[0] == del) { fprintf(stderr, "xlife WM_DELETE t=%.1f\n", now()); XCloseDisplay(d); return 0; }
        }
        double t = now();
        if (mapped >= 0 && !done && t - mapped >= delay) {
            done = 1;
            fprintf(stderr, "xlife action %s t=%.1f after_map=%.1f\n", mode, t, t - mapped);
            if (!strcmp(mode, "destroy")) { XDestroyWindow(d, w); XFlush(d); usleep(1000000); XCloseDisplay(d); return 0; }
            else if (!strcmp(mode, "unmap")) { XWithdrawWindow(d, w, s); XFlush(d); }
            else if (!strcmp(mode, "exit")) { _exit(0); }
            else if (!strcmp(mode, "iconify")) { XIconifyWindow(d, w, s); XFlush(d); }
            else if (!strcmp(mode, "desktop")) {
                XEvent m = { 0 };
                m.xclient.type = ClientMessage; m.xclient.window = w; m.xclient.format = 32;
                m.xclient.message_type = XInternAtom(d, "_NET_WM_DESKTOP", False);
                m.xclient.data.l[0] = 1; m.xclient.data.l[1] = 1;
                XSendEvent(d, RootWindow(d, s), False, SubstructureRedirectMask | SubstructureNotifyMask, &m); XFlush(d);
            }
            else if (!strcmp(mode, "move")) { XMoveWindow(d, w, 2100, 100); XFlush(d); }
            else if (strcmp(mode, "stay")) { fprintf(stderr, "xlife: unknown mode %s\n", mode); return 2; }
        }
        if (mapped >= 0 && t - mapped >= hold) { fprintf(stderr, "xlife hold over t=%.1f\n", t); XDestroyWindow(d, w); XFlush(d); XCloseDisplay(d); return 0; }
        struct pollfd pf = { ConnectionNumber(d), POLLIN, 0 }; poll(&pf, 1, 2);
    }
}
