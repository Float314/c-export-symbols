/* leading comment */
int commented(/* arg */ int x /* after arg */) /* before body */ {
    return x;
}

// A function with line comments around signature
int line_commented(int y) // after params
{
    return y;
}

/* block before */ static /* middle */ int /* name comment? no */ tricky(int z) /* end */ { return z; }
