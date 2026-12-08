/* Deterministic qsort replacement (straight insertion sort), identical to
 * rftg_core::qsort::qsort. Used so that the C reference and the Rust port
 * order equal-comparing elements identically. */
#include <stdlib.h>
#include <string.h>

void rftg_qsort(void *base, size_t n, size_t size,
                int (*cmp)(const void *, const void *))
{
	char *a = base;
	char tmp[4096];
	size_t i, j;

	if (size > sizeof(tmp)) abort();

	for (i = 1; i < n; i++)
	{
		memcpy(tmp, a + i * size, size);
		j = i;
		while (j > 0 && cmp(a + (j - 1) * size, tmp) > 0)
		{
			memcpy(a + j * size, a + (j - 1) * size, size);
			j--;
		}
		memcpy(a + j * size, tmp, size);
	}
}
