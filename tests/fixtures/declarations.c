int declared_only(int x);

int defined(int x) {
    return declared_only(x);
}

extern void external_decl(void);
