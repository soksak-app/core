// MYGO_PATH: the workspace file through which make builds the Go modules against a local checkout of the mygo fork
// . Not written yet.
/** The text of the workspace of MYGO_PATH, from the text of go.work, the folder of the repository and the checkout. */
export function mygoWork(goWork) {
  return goWork;
}
