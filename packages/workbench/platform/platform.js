// Selects the operating system on which the frontend is staged. An application is built on the system that it runs on, so
// staging takes the modules of that system from the platform folder of the application runtime (docs/spec/plugins.md#staged-layout).
//   system   the name of the platform folder of the system: darwin, linux or windows
const systems = {
  darwin: "darwin",
  linux: "linux",
  win32: "windows",
};

export const system = systems[process.platform];
if (system === undefined) throw new Error(`no platform folder for ${process.platform}`);
