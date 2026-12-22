typedef int (*cmp_fn)(const void *, const void *);

int apply(int (*fn)(int, int), int a, int b) {
    return fn(a, b);
}

cmp_fn get_cmp(void) {
    return 0;
}
