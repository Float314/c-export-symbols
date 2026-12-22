struct Point {
    int x;
    int y;
};

struct Point make_point(int x, int y) {
    struct Point p;
    p.x = x;
    p.y = y;
    return p;
}

void move_point(struct Point *p, int dx, int dy) {
    p->x += dx;
    p->y += dy;
}
