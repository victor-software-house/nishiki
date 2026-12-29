// CUE coverage fixture exercising every rule and pattern of Shiki's cue grammar.
/* Multi-line
   block comment */
package schema

import "strings"
import alias "example.com/org/pkg:custom"
import (
	"list";
	s "encoding/json:json"
	/* comment inside imports */
	@invalid_in_imports
)

#Definition:: {
	@protobuf(1,name=config,nested(a=b,"str",#'raw'#,unquoted,=bad))
	bound = { x: 1 }
	required!: string & !=""
	optional?: bool | *true
	flag:      false | null | _ | _|_
	nums: {
		f1:  1_000.25e+3
		f2:  12.
		f3:  42e-1
		f4:  .5e2
		si1: 1.5Gi
		si2: 2M
		si3: .5Ki
		d1:  0
		d2:  1_234_567
		b1:  0b1010_0101
		h1:  0xDEAD_beef
		h2:  0X0f
		o1:  0o755
		o2:  07_7
	}
	types: {
		t1:  bool & int & int8 & int16 & int32 & int64 & int128
		t2:  uint & uint8 & uint16 & uint32 & uint64 & uint128
		t3:  float & float32 & float64 & string & bytes & number & rune
	}
	ops: {
		a: 1 + 2 - 3 * 4 / 5
		w: 10 div 3 + 10 mod 3 + 10 quo 3 + 10 rem 3
		c: (1 == 1) && (1 != 2) || !(1 <= 2) && (2 >= 1) && (1 < 2) && (2 > 1)
		r: "abc" =~ "a.*" && "abc" !~ "z.*"
		s: a & b | c
		m: cfg.member._hidden
	}
	calls: {
		n: len(items) + close({}) + and([true]) + or([false])
		u: strings.ToUpper("hello")
		p: (1 + 2)
		bad_paren: (1 + ~)
	}
	comp: {
		for k, v in items if v > 0 {
			let doubled = v * 2
			"\(k)": doubled
		}
		for x in items {
			(x): x
		}
		[alias = string]: int
		list: [1, 2, ..., ~]
	}
	arrow: a <- b
	strings: {
		s1: "double \" \n \u0041 \U00000041 \012 \x41 \z \(alias)"
		s2: """
			multiline \""" \t \u0042 \U00000042 \012 \x42 \q \(alias)
			"""
		s3: 'single \' \n \u0041 \U00000041 \012 \x41 \z \(alias)'
		s4: '''
			single multi \''' \r \u0042 \U00000042 \012 \x42 \q \(alias)
			'''
		r1: #"raw \#" \#n \#u0041 \#U00000041 \#012 \#x41 \#z \#(alias)"#
		r2: #"""
			raw multi \#""" \#t \#u0042 \#U00000042 \#012 \#x42 \#q \#(alias)
			"""#
		r3: #'raw single \#' \#n \#u0041 \#U00000041 \#012 \#x41 \#z \#(alias)'#
		r4: #'''
			raw single multi \#''' \#r \#u0042 \#U00000042 \#012 \#x42 \#q \#(alias)
			'''#
		bt: `backtick raw`
	}
	...
	~invalid_in_braces
}
