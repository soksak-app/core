package platform

// SocketPathLimit answers the length limit in bytes of a unix socket path: sockaddr_un.sun_path has 108 bytes on Linux (sys/un.h),
// and the last of them is the terminating NUL.
func SocketPathLimit() (int, error) {
	return 107, nil
}
