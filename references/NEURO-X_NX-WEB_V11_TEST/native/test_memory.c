#include "nxweb_memory.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <openssl/sha.h>
static int verify(const uint8_t *p,size_t n,const uint8_t digest[32]){uint8_t out[32];return SHA256(p,n,out)!=NULL && memcmp(out,digest,32)==0;}
static int visit(const uint8_t *u,size_t un,const uint8_t *t,size_t tn,void *ctx){int *n=ctx;(*n)++;printf("%.*s | %.*s\n",(int)un,u,(int)tn,t);return 1;}
int main(int argc,char **argv){
 if(argc!=2)return 1; FILE *f=fopen(argv[1],"rb");if(!f)return 1;
 fseek(f,0,SEEK_END);long len=ftell(f);rewind(f);if(len<48)return 1;
 uint8_t *p=malloc((size_t)len);if(!p||fread(p,1,len,f)!=(size_t)len)return 1;fclose(f);
 int n=0;int result=nxweb_visit(p,len,verify,visit,&n);printf("valid_records=%d callbacks=%d\n",result,n);if(result!=8||n!=8)return 2;
 p[len-1]^=1;n=0;int bad=nxweb_visit(p,len,verify,visit,&n);printf("corrupt=%d callbacks=%d\n",bad,n);if(bad!=-1||n)return 3;
 p[len-1]^=1;n=0;bad=nxweb_visit(p,len-1,verify,visit,&n);printf("truncated=%d callbacks=%d\n",bad,n);free(p);return (bad==-1&&n==0)?0:4;
}
