def hello [...args:string] {
    let data =  {
      name : "something",
      data : ($args |  str join " ")
    }

    $data | to json
}

def failed [ msg:string ] {
    let val = {
      success : false,
      reason : ($msg |  str join " ")
    }
    $val | to json
}

def main [ cmd?:string, ...args:string ] {
  if $cmd == null {
    failed "please provide a function "
  }
  match $cmd {
  "hello" => {
    if ($args | is-empty) {
      failed "need argument "
    } else {
      hello ...$args
    }
  },
  _ => { failed "what command" }
    }
}
