// libc++ (אנדרואיד ו-macOS) מודדת זמן קבצים ב-__int128, ואין לו הדפסה מובנית
#pragma once
#ifdef __cplusplus
#include <ostream>
inline std::ostream & operator<<(std::ostream & o, __int128 v) { return o << static_cast<long long>(v); }
#endif
