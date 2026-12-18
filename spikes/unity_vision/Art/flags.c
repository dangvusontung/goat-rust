// Draw Unicode country strings with the system colour font, 16 columns of 64 px.
#include <stdio.h>
#include <string.h>
extern void *cairo_image_surface_create(int,int,int),*cairo_create(void*);
extern void cairo_move_to(void*,double,double);
extern int cairo_surface_write_to_png(void*,const char*);
extern void *pango_cairo_create_layout(void*),*pango_font_description_from_string(const char*);
extern void pango_layout_set_font_description(void*,void*),pango_layout_set_text(void*,const char*,int);
extern void pango_cairo_show_layout(void*,void*);
int main(void){
    void *s=cairo_image_surface_create(0,1024,1024),*cr=cairo_create(s);
    void *layout=pango_cairo_create_layout(cr);
    pango_layout_set_font_description(layout,pango_font_description_from_string("Noto Color Emoji 44px"));
    char buf[128];
    for(int i=0;fgets(buf,sizeof buf,stdin);i++){
        if(i>=256)return 1;
        cairo_move_to(cr,i%16*64+4,i/16*64+6);
        pango_layout_set_text(layout,buf,strcspn(buf,"\n"));
        pango_cairo_show_layout(cr,layout);
    }
    return cairo_surface_write_to_png(s,"Assets/Resources/Flags.png");
}
