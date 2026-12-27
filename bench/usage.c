// usage PID   What an app and every helper process that belongs to it use together, as JSON.
// macOS starts the helpers of WebKit by itself, so they are not children of the app. The system knows whose they are.
#include <libproc.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
extern pid_t responsibility_get_pid_responsible_for_pid(pid_t);
int main(int n, char **a) {
    if (n < 2) return 1;
    pid_t root = atoi(a[1]), all[8192];
    int list = n > 2, count = proc_listallpids(all, sizeof all), procs = 0, unread = 0;
    mach_timebase_info_data_t t; mach_timebase_info(&t);
    double mem = 0, joule = 0, cpu = 0, wakes = 0;
    for (int i = 0; i < count; i++) {
        if (all[i] != root && responsibility_get_pid_responsible_for_pid(all[i]) != root) continue;
        struct rusage_info_v6 r;
        if (proc_pid_rusage(all[i], RUSAGE_INFO_V6, (rusage_info_t *)&r)) { unread++; continue; }
        procs++; mem += r.ri_phys_footprint; joule += r.ri_energy_nj / 1e9;
        cpu += (double)(r.ri_user_time + r.ri_system_time) * t.numer / t.denom / 1e9;
        wakes += r.ri_pkg_idle_wkups + r.ri_interrupt_wkups;
        if (list) { char name[256] = ""; proc_name(all[i], name, sizeof name); fprintf(stderr, "%6d %7.1f MB %6.2f J %6.2f s  %s\n", all[i], r.ri_phys_footprint / 1048576.0, r.ri_energy_nj / 1e9, (double)(r.ri_user_time + r.ri_system_time) * t.numer / t.denom / 1e9, name); }
    }
    printf("{\"procs\":%d,\"unread\":%d,\"mb\":%.1f,\"joule\":%.3f,\"cpu\":%.3f,\"wakes\":%.0f}\n", procs, unread, mem / 1048576, joule, cpu, wakes);
}
